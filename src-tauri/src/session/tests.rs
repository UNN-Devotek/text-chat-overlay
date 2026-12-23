use super::*;
use crate::{
    ids::PlayerId,
    relay::{
        transport::{Event as Wire, WriteResult},
        wire::ServerFrame,
    },
};

fn now(ms: u64) -> Now {
    Now {
        mono: Duration::from_millis(ms),
        unix_ms: 0,
    }
}
fn account(generation: u64, token: &str) -> Event {
    Event::Account {
        generation: Id(generation),
        credential: Some(Credential {
            id: PlayerId(7),
            token: token.into(),
            expires_ms: 0,
        }),
    }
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
        s.handle(now(0), Event::Visible(true)).as_slice(),
        [Effect::Open(Id(1))]
    ));
    s
}
fn connected() -> Wire {
    Wire::Frame(ServerFrame::Connected { playback: vec![] })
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
        whisper_target: None,
        has_mention: false,
    }
}

#[test]
fn auth_and_playback_precede_chat_and_resume_with_maximum() {
    let mut s = start();
    assert!(matches!(
        s.handle(now(1), socket(1, Wire::Opened)).as_slice(),
        [Effect::Authenticate(
            _,
            ClientFrame::Auth {
                last_msg_got: None,
                ..
            }
        )]
    ));
    assert!(s.handle(now(1), socket(1, connected())).is_empty());
    assert!(s.can_send().is_none());
    s.handle(now(2), socket(1, written()));
    let renewal = Wire::Frame(ServerFrame::NewAuthToken {
        token: "b".into(),
        expires_ms: 1,
    });
    assert!(matches!(
        s.handle(now(2), socket(1, renewal)).as_slice(),
        [Effect::Renew(Id(1), _)]
    ));
    let playback = Wire::Frame(ServerFrame::Connected {
        playback: vec![row(5), row(3)],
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
        matches!(s.handle(now(1005),socket(2,Wire::Opened)).as_slice(),[Effect::Authenticate(_,ClientFrame::Auth{last_msg_got:Some(7),credential})] if credential.token.expose_secret()=="b")
    );
}

#[test]
fn rejection_wins_over_close_until_token_changes() {
    let mut s = start();
    s.handle(now(0), socket(1, Wire::Opened));
    s.handle(now(1), socket(1, written()));
    let reject = Wire::Frame(ServerFrame::AuthError(AuthErrorCode::Other));
    assert!(matches!(
        s.handle(now(2), socket(1, reject)).as_slice(),
        [Effect::Rejected(..), Effect::Close(Id(1))]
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
fn timeout_and_shutdown_never_overlap_connections() {
    let mut s = start();
    s.handle(now(14000), socket(1, Wire::Opened));
    s.handle(now(14001), socket(1, written()));
    s.handle(now(25000), tick());
    assert_eq!(s.projection().problem, Some(Code::SlowSignIn));
    s.handle(now(28000), socket(1, Wire::Frame(ServerFrame::Config)));
    assert!(matches!(
        s.handle(now(29000), tick()).as_slice(),
        [Effect::Close(_)]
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
        [Effect::Close(Id(2))]
    ));
    assert!(s.handle(now(31003), Event::GameRunning(true)).is_empty());
    assert_eq!(s.next_deadline(), None);
}

#[test]
fn visibility_grace_and_account_switch_clear_only_the_right_state() {
    let mut s = start();
    s.handle(now(0), socket(1, Wire::Opened));
    s.handle(now(1), socket(1, written()));
    s.handle(now(2), socket(1, connected()));
    s.handle(
        now(3),
        socket(1, Wire::Frame(ServerFrame::Message(row(22)))),
    );
    s.handle(now(4), Event::Visible(false));
    s.handle(now(100), Event::Visible(false));
    assert_eq!(s.next_deadline(), Some(now(20004).mono));
    s.handle(now(101), Event::GameRunning(true));
    assert!(s.handle(now(20004), tick()).is_empty());
    assert_eq!(s.can_send(), Some(Id(1)));
    assert!(matches!(
        s.handle(now(20005), account(2, "c")).as_slice(),
        [Effect::Close(Id(1))]
    ));
    s.handle(now(20006), socket(1, Wire::Closed(Failure::Local)));
    assert!(matches!(
        s.handle(now(20007), socket(2, Wire::Opened)).as_slice(),
        [Effect::Authenticate(
            _,
            ClientFrame::Auth {
                last_msg_got: None,
                ..
            }
        )]
    ));
}

#[test]
fn rate_limit_survives_manual_retry_and_permanent_failure_stops() {
    let mut s = start();
    let failure = Failure::Http {
        status: 429,
        retry_after: Some(Duration::from_secs(10)),
    };
    s.handle(now(1), socket(1, Wire::Closed(failure)));
    assert_eq!(s.projection().problem, Some(Code::RateLimited));
    assert!(s.handle(now(2), Event::Retry).is_empty());
    assert_eq!(s.next_deadline(), Some(now(10001).mono));
    s.handle(now(10001), tick());
    s.handle(
        now(10002),
        socket(2, Wire::Closed(Failure::Remote(Some(1008)))),
    );
    assert_eq!(
        s.projection(),
        Projection {
            phase: Phase::Stopped,
            problem: Some(Code::Protocol)
        }
    );
    assert_eq!(s.next_deadline(), None);
}

#[test]
fn recovery_warns_only_after_prolonged_outage_and_resets_jitter() {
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
        [Effect::Playback(_), Effect::Notice(Code::MissedMessages)]
    ));
    s.handle(at, socket(8, Wire::Closed(Failure::Io)));
    assert_eq!(
        s.next_deadline().unwrap() - at.mono,
        Duration::from_millis(999)
    );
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
        s.message(msg(Channel::Global), &[]),
        Err(Code::Disconnected)
    ));
    s.handle(now(1), socket(1, Wire::Opened));
    s.handle(now(2), socket(1, written()));
    s.handle(now(3), socket(1, connected()));
    assert!(s.message(msg(Channel::Global), &[]).is_ok());
    let mut long = msg(Channel::Global);
    long.message.push('x');
    assert!(matches!(s.message(long, &[]), Err(Code::TooLong)));
    assert!(matches!(
        s.message(msg(Channel::Dm), &[]),
        Err(Code::WrongTarget)
    ));
    assert!(matches!(
        s.message(msg(Channel::Party), &[]),
        Err(Code::NoGameRoute)
    ));
    assert!(s.message(msg(Channel::Party), &[Channel::Party]).is_ok());
}
