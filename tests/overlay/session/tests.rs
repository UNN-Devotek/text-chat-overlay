use super::*;
use crate::{
    ids::PlayerId,
    relay::{
        transport::{Event as Wire, WriteResult},
        wire::ServerFrame,
    },
};
use secrecy::ExposeSecret;

fn now(ms: u64) -> Now {
    Now {
        mono: Duration::from_millis(ms),
        unix_ms: 0,
    }
}
fn credential(token: &str) -> Credential {
    Credential {
        id: PlayerId(7),
        name: None,
        token: token.into(),
        expires_ms: 0,
    }
}
fn account(generation: u64, token: &str) -> Event {
    Event::Account {
        generation: Id(generation),
        credential: Some(credential(token)),
        keep_socket: false,
    }
}
fn exchange(attempt: u64) -> Event {
    Event::Exchange(Some(Exchange {
        attempt: Id(attempt),
        code: "code".into(),
        code_verifier: "verifier".into(),
    }))
}
fn renewal(token: &str) -> Wire {
    Wire::Frame(ServerFrame::NewAuthToken {
        token: token.into(),
        expires_ms: 1,
    })
}
fn socket(id: u64, event: Wire) -> Event {
    Event::Socket {
        output: Output {
            generation: Id(id),
            event,
        },
        random: u32::MAX,
    }
}
fn tick() -> Event {
    Event::Tick { random: u32::MAX }
}
fn start() -> Session {
    let mut s = Session::default();
    assert!(s.handle(now(0), account(1, "a")).is_empty());
    assert!(matches!(
        s.handle(now(0), Event::Demand(true)).as_slice(),
        [Effect::Open(Id(1))]
    ));
    s
}
fn online() -> Session {
    let mut s = start();
    s.handle(now(0), socket(1, Wire::Opened));
    s.handle(now(1), socket(1, written()));
    s.handle(now(2), socket(1, connected()));
    assert_eq!(s.can_send(), Some(Id(1)));
    s
}
fn connected() -> Wire {
    Wire::Frame(ServerFrame::Connected {
        playback: vec![],
        moderator: false,
    })
}
fn written() -> Wire {
    Wire::Write(WriteResult::Written)
}
fn row(timestamp: i64) -> IncomingMessage {
    IncomingMessage {
        timestamp,
        channel: Channel::Global,
        sender: "A".into(),
        message: "hello".into(),
        tag: None,
        tag_color: None,
        color: None,
        msg_color: None,
        whisper_target: None,
        has_mention: false,
    }
}

#[test]
fn auth_and_playback_precede_chat_and_resume_with_maximum() {
    let mut s = start();
    assert!(matches!(
        s.handle(now(1), socket(1, Wire::Opened)).as_slice(),
        [Effect::Authenticate(ClientFrame::Auth {
            last_msg_got: None,
            ..
        })]
    ));
    assert!(s.handle(now(1), socket(1, connected())).is_empty());
    assert!(s.can_send().is_none());
    s.handle(now(2), socket(1, written()));
    assert!(matches!(
        s.handle(now(2), socket(1, renewal("b"))).as_slice(),
        [Effect::Renew(Id(1), _)]
    ));
    let playback = Wire::Frame(ServerFrame::Connected {
        playback: vec![row(5), row(3)],
        moderator: false,
    });
    assert!(
        matches!(s.handle(now(3),socket(1,playback)).as_slice(),[Effect::Playback(rows)] if rows[0].timestamp==5 && rows[1].timestamp==3)
    );
    assert!(s.handle(now(3), socket(1, connected())).is_empty());
    for t in [7, 7, 4] {
        assert!(matches!(
            s.handle(now(4), socket(1, Wire::Frame(ServerFrame::Message(row(t)))))
                .as_slice(),
            [Effect::Live(_)]
        ));
    }
    s.handle(now(5), socket(1, Wire::Closed(Failure::Remote(Some(1000)))));
    assert_eq!(s.next_deadline(), Some(now(1004).mono));
    s.handle(now(1004), tick());
    assert!(
        matches!(s.handle(now(1005),socket(2,Wire::Opened)).as_slice(),[Effect::Authenticate(ClientFrame::Auth{last_msg_got:Some(7),credential})] if credential.token.expose_secret()=="b")
    );
}

#[test]
fn the_moderator_flag_outlives_a_lost_connection_but_not_the_account() {
    let answer = |moderator| {
        Wire::Frame(ServerFrame::Connected {
            playback: vec![],
            moderator,
        })
    };
    let mut s = start();
    assert_eq!(s.moderator(), None);
    s.handle(now(0), socket(1, Wire::Opened));
    s.handle(now(1), socket(1, written()));
    s.handle(now(2), socket(1, answer(true)));
    s.handle(now(3), socket(1, Wire::Closed(Failure::Remote(Some(1000)))));
    assert_eq!(s.moderator(), Some(true));
    s.handle(now(1002), tick());
    s.handle(now(1003), socket(2, Wire::Opened));
    s.handle(now(1004), socket(2, written()));
    s.handle(now(1005), socket(2, answer(false)));
    assert_eq!(s.moderator(), Some(false));
    s.handle(now(1006), account(2, "b"));
    assert_eq!(s.moderator(), None);
}

#[test]
fn a_refresh_signs_in_again_and_a_repeated_answer_updates_the_moderator() {
    let mut s = online();
    let answer = Wire::Frame(ServerFrame::Connected {
        playback: vec![row(9)],
        moderator: true,
    });
    assert!(s.handle(now(3), socket(1, answer)).is_empty());
    assert_eq!(s.moderator(), Some(true));

    assert!(matches!(
        s.handle(now(4), Event::Retry).as_slice(),
        [Effect::Close]
    ));
    assert!(s.handle(now(4), Event::Retry).is_empty());
    assert!(matches!(
        s.handle(now(5), socket(1, Wire::Closed(Failure::Local)))
            .as_slice(),
        [Effect::Open(Id(2))]
    ));
}

#[test]
fn retry_sends_a_rejected_token_once_more() {
    let mut s = start();
    s.handle(now(0), socket(1, Wire::Opened));
    s.handle(now(1), socket(1, written()));
    let reject = Wire::Frame(ServerFrame::AuthError(AuthErrorCode::Other));
    s.handle(now(2), socket(1, reject));
    s.handle(now(3), socket(1, Wire::Closed(Failure::Io)));
    assert!(matches!(
        s.handle(now(4), Event::Retry).as_slice(),
        [Effect::Open(Id(2))]
    ));
}

#[test]
fn a_refresh_ends_the_wait_after_a_failure() {
    let mut s = start();
    s.handle(now(1), socket(1, Wire::Closed(Failure::Io)));
    assert_eq!(s.projection().phase, Phase::Backoff);
    assert!(matches!(
        s.handle(now(2), Event::Retry).as_slice(),
        [Effect::Open(Id(2))]
    ));
}

#[test]
fn rejection_wins_over_close_until_token_changes() {
    let mut s = start();
    s.handle(now(0), socket(1, Wire::Opened));
    s.handle(now(1), socket(1, written()));
    let reject = Wire::Frame(ServerFrame::AuthError(AuthErrorCode::Other));
    assert!(matches!(
        s.handle(now(2), socket(1, reject)).as_slice(),
        [Effect::Rejected(..), Effect::Close]
    ));
    s.handle(now(3), socket(1, Wire::Closed(Failure::Io)));
    assert!(s.handle(now(4), account(1, "a")).is_empty());
    assert_eq!(s.projection().phase, Phase::ReauthenticationRequired);
    assert!(matches!(
        s.handle(now(5), account(1, "b")).as_slice(),
        [Effect::Open(Id(2))]
    ));
}

#[test]
fn chat_instead_of_connected_means_an_unknown_account_after_a_short_wait() {
    let mut s = start();
    s.handle(now(0), socket(1, Wire::Opened));
    s.handle(now(1), socket(1, written()));
    let notice = || Wire::Frame(ServerFrame::Message(row(1)));
    assert!(s.handle(now(2), socket(1, notice())).is_empty());
    assert_eq!(s.projection().phase, Phase::Authenticating);
    assert!(matches!(
        s.handle(now(3_002), tick()).as_slice(),
        [
            Effect::Close,
            Effect::Rejected(Id(1), _, AuthErrorCode::Unregistered)
        ]
    ));
    s.handle(now(3_003), socket(1, Wire::Closed(Failure::Local)));
    assert_eq!(s.projection().phase, Phase::ReauthenticationRequired);

    let mut s = start();
    s.handle(now(0), socket(1, Wire::Opened));
    s.handle(now(1), socket(1, written()));
    s.handle(now(2), socket(1, notice()));
    s.handle(now(3), socket(1, connected()));
    assert_eq!(s.can_send(), Some(Id(1)));
}

#[test]
fn timeout_and_shutdown_never_overlap_connections() {
    let mut s = start();
    s.handle(now(14000), socket(1, Wire::Opened));
    s.handle(now(14001), socket(1, written()));
    s.handle(now(25000), tick());
    assert_eq!(s.projection().problem, Some(Code::SlowSignIn));
    s.handle(
        now(28000),
        socket(1, Wire::Frame(ServerFrame::Config(Default::default()))),
    );
    assert!(matches!(
        s.handle(now(29000), tick()).as_slice(),
        [Effect::Close]
    ));
    assert!(s.handle(now(30000), tick()).is_empty());
    assert!(matches!(
        s.handle(now(31000), socket(1, Wire::Closed(Failure::Local)))
            .as_slice(),
        [Effect::Open(Id(2))]
    ));
    assert!(s.handle(now(31001), socket(1, connected())).is_empty());
    assert!(matches!(
        s.handle(now(31002), Event::Shutdown).as_slice(),
        [Effect::Close]
    ));
    assert!(s.handle(now(31003), Event::Demand(true)).is_empty());
    assert!(matches!(
        s.handle(now(31004), socket(2, renewal("late"))).as_slice(),
        []
    ));
    assert!(
        s.handle(now(31005), socket(2, Wire::Closed(Failure::Local)))
            .is_empty()
    );
    assert_eq!(s.next_deadline(), None);
}

#[test]
fn an_account_switch_forgets_the_cursor() {
    let mut s = online();
    let message = Wire::Frame(ServerFrame::Message(row(22)));
    s.handle(now(3), socket(1, message));
    assert!(matches!(
        s.handle(now(4), account(2, "c")).as_slice(),
        [Effect::Close]
    ));
    s.handle(now(5), socket(1, Wire::Closed(Failure::Local)));
    assert!(matches!(
        s.handle(now(6), socket(2, Wire::Opened)).as_slice(),
        [Effect::Authenticate(ClientFrame::Auth {
            last_msg_got: None,
            ..
        })]
    ));
}

#[test]
fn a_renewal_queued_behind_the_close_survives() {
    let mut s = online();
    s.handle(now(3), Event::Demand(false));
    assert!(matches!(
        s.handle(now(4), socket(1, renewal("b"))).as_slice(),
        [Effect::Renew(Id(1), _)]
    ));
    s.handle(now(5), socket(1, Wire::Closed(Failure::Local)));
    s.handle(now(6), Event::Demand(true));
    assert!(
        matches!(s.handle(now(7), socket(2, Wire::Opened)).as_slice(), [Effect::Authenticate(ClientFrame::Auth { credential, .. })] if credential.token.expose_secret() == "b")
    );

    s.handle(now(8), socket(2, written()));
    s.handle(now(9), account(2, "other"));
    assert!(matches!(
        s.handle(now(10), socket(2, renewal("c"))).as_slice(),
        [Effect::Renew(Id(1), _)]
    ));
    s.handle(now(11), socket(2, Wire::Closed(Failure::Local)));
    assert!(
        matches!(s.handle(now(12), socket(3, Wire::Opened)).as_slice(), [Effect::Authenticate(ClientFrame::Auth { credential, .. })] if credential.token.expose_secret() == "other")
    );

    s.handle(now(13), socket(3, written()));
    s.handle(now(14), Event::Shutdown);
    assert!(matches!(
        s.handle(now(15), socket(3, renewal("d"))).as_slice(),
        [Effect::Renew(Id(2), _)]
    ));
}

#[test]
fn a_renewal_or_rejection_at_the_deadline_counts() {
    let at_deadline = |event| {
        let mut s = start();
        s.handle(now(0), socket(1, Wire::Opened));
        s.handle(now(1), socket(1, written()));
        let effects = s.handle(now(15_000), socket(1, event));
        (effects, s.projection().phase)
    };
    assert!(matches!(
        at_deadline(renewal("new")),
        (effects, Phase::Backoff) if matches!(effects.as_slice(), [Effect::Close, Effect::Renew(Id(1), _)])
    ));
    let reject = Wire::Frame(ServerFrame::AuthError(AuthErrorCode::Expired));
    assert!(matches!(
        at_deadline(reject),
        (effects, Phase::ReauthenticationRequired)
            if matches!(effects.as_slice(), [Effect::Close, Effect::Rejected(Id(1), _, AuthErrorCode::Expired)])
    ));
}

#[test]
fn an_exchange_hands_its_socket_to_the_new_account() {
    let mut s = Session::default();
    assert!(matches!(
        s.handle(now(0), exchange(5)).as_slice(),
        [Effect::Open(Id(1))]
    ));
    assert!(matches!(
        s.handle(now(1), socket(1, Wire::Opened)).as_slice(),
        [Effect::Authenticate(ClientFrame::SignIn { .. })]
    ));
    s.handle(now(2), socket(1, written()));
    assert!(s.handle(now(2), socket(1, connected())).is_empty());
    assert_eq!(s.can_send(), None, "chat must wait for the new account");
    let accepted = Wire::Frame(ServerFrame::SignedIn(credential("new")));
    assert!(matches!(
        s.handle(now(3), socket(1, accepted)).as_slice(),
        [Effect::SignedIn { attempt: Id(5), .. }]
    ));
    s.handle(now(3), Event::Demand(true));
    let adopted = Event::Account {
        generation: Id(1),
        credential: Some(credential("new")),
        keep_socket: true,
    };
    assert!(s.handle(now(3), adopted).is_empty());
    assert!(matches!(
        s.handle(now(4), socket(1, renewal("newer"))).as_slice(),
        [Effect::Renew(Id(1), _)]
    ));
    assert!(matches!(
        s.handle(now(5), socket(1, connected())).as_slice(),
        [Effect::Playback(_)]
    ));
    assert_eq!(s.can_send(), Some(Id(1)));
}

#[test]
fn a_failed_exchange_returns_to_the_previous_account_once() {
    let mut s = online();
    assert!(matches!(
        s.handle(now(3), exchange(5)).as_slice(),
        [Effect::Close]
    ));
    assert!(matches!(
        s.handle(now(4), socket(1, Wire::Closed(Failure::Local)))
            .as_slice(),
        [Effect::Open(Id(2))]
    ));
    s.handle(now(5), socket(2, Wire::Opened));
    s.handle(now(6), socket(2, written()));
    let refused = Wire::Frame(ServerFrame::AuthError(AuthErrorCode::Invalid));
    assert!(matches!(
        s.handle(now(7), socket(2, refused)).as_slice(),
        [Effect::Close, Effect::ExchangeFailed { attempt: Id(5) }]
    ));
    assert!(matches!(
        s.handle(now(8), socket(2, Wire::Closed(Failure::Io)))
            .as_slice(),
        [Effect::Open(Id(3))]
    ));
    assert!(matches!(
        s.handle(now(9), socket(3, Wire::Opened)).as_slice(),
        [Effect::Authenticate(ClientFrame::Auth { .. })]
    ));

    s.handle(now(10), exchange(6));
    s.handle(now(11), socket(3, Wire::Closed(Failure::Local)));
    assert!(matches!(
        s.handle(now(12), Event::Exchange(None)).as_slice(),
        [Effect::Close]
    ));
    assert!(matches!(
        s.handle(now(13), socket(4, Wire::Closed(Failure::Local)))
            .as_slice(),
        [Effect::Open(Id(5))]
    ));
}

#[test]
fn a_proxy_without_a_running_relay_is_retried() {
    let mut s = start();
    let rejected = |status| {
        Wire::Closed(Failure::Http {
            status,
            retry_after: None,
        })
    };
    s.handle(now(1), socket(1, rejected(404)));
    assert_eq!(s.projection().phase, Phase::Backoff);
    s.handle(now(2000), tick());
    s.handle(now(2001), socket(2, rejected(403)));
    assert_eq!(s.projection().phase, Phase::Stopped);
}

#[test]
fn rate_limit_survives_manual_retry_and_permanent_failure_stops() {
    let mut s = start();
    let failure = Failure::Http {
        status: 429,
        retry_after: Some(Duration::from_secs(60)),
    };
    s.handle(now(1), socket(1, Wire::Closed(failure)));
    assert_eq!(s.projection().problem, Some(Code::RateLimited));
    assert!(s.handle(now(2), Event::Retry).is_empty());
    assert_eq!(s.next_deadline(), Some(now(25_000).mono));
    assert!(s.handle(now(25_000), tick()).is_empty());
    assert_eq!(s.projection().problem, Some(Code::RateLimited));
    assert!(matches!(
        s.handle(now(25_001), exchange(5)).as_slice(),
        [Effect::ExchangeFailed { attempt: Id(5) }]
    ));
    assert_eq!(s.projection().problem, Some(Code::RateLimited));
    assert_eq!(s.next_deadline(), Some(now(60_001).mono));
    s.handle(now(60_001), tick());
    s.handle(
        now(60_002),
        socket(2, Wire::Closed(Failure::Remote(Some(1008)))),
    );
    assert_eq!(
        s.projection(),
        Projection {
            phase: Phase::Stopped,
            problem: Some(Code::Protocol),
            moderator: false,
        }
    );
    assert_eq!(s.next_deadline(), None);
}

#[test]
fn jitter_doubles_up_to_its_limit_and_resets_after_recovery() {
    let mut s = start();
    s.handle(now(1), socket(1, Wire::Opened));
    s.handle(now(2), socket(1, written()));
    s.handle(now(3), socket(1, connected()));
    s.handle(now(4), socket(1, Wire::Closed(Failure::Io)));
    for (i, delay) in [999, 1999, 3999, 7999, 15999, 15999]
        .into_iter()
        .enumerate()
    {
        let end = s.next_deadline().unwrap();
        s.handle(
            Now {
                mono: end,
                unix_ms: 0,
            },
            tick(),
        );
        s.handle(
            Now {
                mono: end,
                unix_ms: 0,
            },
            socket(i as u64 + 2, Wire::Closed(Failure::Io)),
        );
        assert_eq!(
            s.next_deadline().unwrap() - end,
            Duration::from_millis((2 * delay + 1).min(15999))
        );
    }
    let at = Now {
        mono: s.next_deadline().unwrap(),
        unix_ms: 0,
    };
    s.handle(at, tick());
    s.handle(at, socket(8, Wire::Opened));
    s.handle(at, socket(8, written()));
    assert!(matches!(
        s.handle(at, socket(8, connected())).as_slice(),
        [Effect::Playback(_)]
    ));
    let mut unstable = at;
    unstable.mono += STABLE - Duration::from_millis(1);
    let mut stable = at;
    stable.mono += STABLE;
    for (end, delay) in [(unstable, 15999), (stable, 999)] {
        s.connected_at = Some(at.mono);
        s.active = true;
        s.deadline = None;
        s.handle(end, socket(8, Wire::Closed(Failure::Io)));
        assert_eq!(
            s.next_deadline().unwrap() - end.mono,
            Duration::from_millis(delay)
        );
    }
}

#[test]
fn waking_replaces_an_open_connection_and_keeps_the_cursor() {
    let mut s = online();
    s.handle(
        now(3),
        socket(1, Wire::Frame(ServerFrame::Message(row(22)))),
    );
    assert!(matches!(
        s.handle(now(4), Event::Resumed).as_slice(),
        [Effect::Close]
    ));
    assert_eq!(s.can_send(), None);
    assert!(matches!(
        s.handle(now(5), socket(1, Wire::Closed(Failure::Local)))
            .as_slice(),
        [Effect::Open(Id(2))]
    ));
    assert!(matches!(
        s.handle(now(6), socket(2, Wire::Opened)).as_slice(),
        [Effect::Authenticate(ClientFrame::Auth {
            last_msg_got: Some(22),
            ..
        })]
    ));
}

#[test]
fn signing_in_again_clears_a_permanent_failure() {
    let mut s = online();
    s.handle(now(3), socket(1, Wire::Closed(Failure::Remote(Some(1008)))));
    assert_eq!(s.projection().problem, Some(Code::Protocol));
    assert!(matches!(
        s.handle(now(4), exchange(5)).as_slice(),
        [Effect::Open(Id(2))]
    ));
    s.handle(now(5), socket(2, Wire::Opened));
    s.handle(now(6), socket(2, written()));
    let accepted = Wire::Frame(ServerFrame::SignedIn(credential("new")));
    s.handle(now(7), socket(2, accepted));
    assert!(s.handle(now(7), account(1, "new")).is_empty());
    s.handle(now(8), socket(2, connected()));
    assert_eq!(s.can_send(), Some(Id(2)));
}

#[test]
fn gate_checks_final_scalars_recipients_and_bridge_routes() {
    let mut s = start();
    let msg = |channel| OutgoingMessage {
        channel,
        message: "界".repeat(300),
        whisper_target: None,
    };
    assert!(matches!(
        s.message(msg(Channel::Global), None),
        Err(Code::Disconnected)
    ));
    s.handle(now(1), socket(1, Wire::Opened));
    s.handle(now(2), socket(1, written()));
    s.handle(now(3), socket(1, connected()));
    assert!(s.message(msg(Channel::Global), None).is_ok());
    let mut long = msg(Channel::Global);
    long.message.push('x');
    assert!(matches!(s.message(long, None), Err(Code::TooLong)));
    assert!(matches!(
        s.message(msg(Channel::Dm), None),
        Err(Code::WrongTarget)
    ));
    assert!(matches!(
        s.message(msg(Channel::Party), None),
        Err(Code::NoGameRoute)
    ));
    assert!(s.message(msg(Channel::Party), Some(vec![])).is_ok());
}
