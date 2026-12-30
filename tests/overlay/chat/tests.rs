mod review;
mod whispers;
use super::*;
use Channel::{Clan, Dm, Global, Local, Party, Server, Trade};
use review::has_notice;

fn now(seconds: u64) -> Now {
    Now {
        mono: Duration::from_secs(seconds),
        unix_ms: 0,
    }
}
fn account() -> Chat {
    let mut c = Chat::default();
    c.handle(
        now(0),
        Event::Account {
            generation: Id(1),
            active: true,
        },
    );
    c
}
fn msg(channel: Channel, text: &str) -> IncomingMessage {
    IncomingMessage {
        channel,
        message: text.into(),
        timestamp: 5,
        sender: "Peer".into(),
        tag: None,
        tag_color: None,
        color: None,
        msg_color: None,
        has_mention: false,
        whisper_target: None,
    }
}
fn connect(socket: u64, playback: Vec<IncomingMessage>) -> Event {
    Event::Connected {
        account: Id(1),
        socket: Id(socket),
        own_name: None,
        playback,
    }
}
fn live(message: IncomingMessage) -> Event {
    Event::Live {
        socket: Id(1),
        message,
    }
}
fn select(view: View) -> Event {
    Event::Navigate(Navigation::Select { view })
}
fn jump(key: Id) -> Event {
    Event::Navigate(Navigation::Jump { key })
}
fn submit(c: &Chat, text: &str) -> Event {
    let view = c.view.clone();
    let route = c.resolve(view.clone(), text.into()).0.route;
    Event::Submit(Submit {
        view,
        text: text.into(),
        route,
    })
}
fn written(effects: &[Effect]) -> (Id, &OutgoingMessage) {
    effects
        .iter()
        .find_map(|e| match e {
            Effect::Write {
                operation, message, ..
            } => Some((*operation, message)),
            _ => None,
        })
        .unwrap()
}
fn done(operation: Id) -> Event {
    Event::Completed {
        operation,
        result: Ok(()),
    }
}
fn lost() -> Event {
    Event::Lost { socket: Id(1) }
}
fn settings(layout: Layout) -> Event {
    Event::Settings {
        layout: Box::new(layout),
        notifications: Notifications {
            notify_keywords: vec![" FIX ".into()],
            message_sound: MessageSound::MenuTick,
            ..Default::default()
        },
        dots: true,
    }
}

#[test]
fn history_is_arrival_ordered_and_live_duplicates_survive() {
    let mut c = account();
    let mut batch: Vec<_> = (0..2001).map(|i| msg(Global, &i.to_string())).collect();
    batch.push(batch.last().unwrap().clone());
    let effects = c.handle(now(0), connect(1, batch));
    assert!(
        matches!(&effects[..],[Effect::Update(body)] if matches!(**body,UpdateBody::Feed{ref remove,ref append} if remove.is_empty()&&append.len()==2000&&append[0].key==Id(2)))
    );
    let effects = c.handle(now(1), live(msg(Global, "2000")));
    assert!(
        matches!(&effects[0],Effect::Update(body) if matches!(**body,UpdateBody::Feed{ref remove,ref append} if remove==&[Id(2)]&&append[0].key==Id(2002)))
    );
    c.handle(now(2), lost());
    c.handle(now(3), connect(2, vec![msg(Global, "2000")]));
    c.handle(now(4), live(msg(Trade, "stale")));
    assert_eq!(c.rows.back().unwrap().row.key, Id(2002));
}

#[test]
fn long_messages_leave_the_feed_before_the_row_limit() {
    let mut c = account();
    let long = "x".repeat(4 * 1024 * 1024 - 1);
    let batch = (0..5).map(|i| msg(Global, &format!("{i}{long}")));
    c.handle(now(0), connect(1, batch.collect()));
    assert_eq!(c.rows.len(), 4);
    c.handle(now(1), live(msg(Global, "short")));
    assert_eq!(c.rows.front().unwrap().row.key, Id(3));
}

#[test]
fn a_message_to_the_sign_in_name_is_a_mention_without_the_flag_of_the_relay() {
    let mut c = account();
    let connected = Event::Connected {
        account: Id(1),
        socket: Id(1),
        own_name: Some("Tester-".into()),
        playback: vec![msg(Global, "@Tester- hi")],
    };
    c.handle(now(0), connected);
    assert!(c.rows[0].row.mention);
    let own = IncomingMessage {
        sender: "Tester-".into(),
        ..msg(Global, "@Tester- hi")
    };
    for (message, mention) in [
        (msg(Global, "hi @tester-, ok"), true),
        (msg(Global, "<b>@Tester-</b>..."), true),
        (msg(Global, "@Tester-x hi"), false),
        (msg(Global, "@Tester-.x hi"), false),
        (msg(Global, "a@Tester- hi"), false),
        (msg(Global, "@Tester hi"), false),
        (msg(Global, "Tester- hi"), false),
        (own, false),
    ] {
        let text = message.message.clone();
        let effects = c.handle(now(1), live(message));
        assert_eq!(c.rows.back().unwrap().row.mention, mention, "{text}");
        let appears = effects.iter().any(|e| matches!(e, Effect::AutoAppear));
        assert_eq!(appears, mention, "{text}");
    }
}

#[test]
fn a_notification_interrupts_the_pause_after_a_message_but_never_the_reverse() {
    let mut c = account();
    c.handle(now(0), settings(Layout::default()));
    c.handle(now(0), connect(1, vec![]));
    c.handle(now(0), select(View::Combined));
    for (t, channel, text, wanted) in [
        (10, Global, "hello", Some(Cue::Message)),
        (11, Global, "again", None),
        (12, Global, "fix", Some(Cue::Notification)),
        (14, Global, "hello", None),
        (15, Global, "hello", Some(Cue::Message)),
        (16, Dm, "psst", Some(Cue::Notification)),
    ] {
        let effects = c.handle(now(t), live(msg(channel, text)));
        let cue = effects.iter().find_map(|e| match e {
            Effect::Update(body) => match **body {
                UpdateBody::Action {
                    value: UiAction::Sound { cue },
                } => Some(cue),
                _ => None,
            },
            _ => None,
        });
        assert_eq!(cue, wanted, "{t} {text}");
    }
}

#[test]
fn a_channel_off_screen_plays_each_cue_once_until_the_player_opens_it() {
    let mut c = account();
    c.handle(now(0), settings(Layout::default()));
    c.handle(now(0), connect(1, vec![]));
    c.handle(now(0), select(View::Channel { id: Global }));
    let mut sounds = |t, channel, text| {
        let effects = c.handle(now(t), live(msg(channel, text)));
        if t == 40 {
            c.handle(now(t), select(View::Channel { id: Trade }));
            c.handle(now(t), select(View::Channel { id: Global }));
        }
        effects.iter().any(|e| {
            matches!(e, Effect::Update(body) if matches!(**body, UpdateBody::Action { value: UiAction::Sound { .. } }))
        })
    };
    for (t, channel, text, wanted) in [
        (10, Trade, "hello", true),
        (20, Trade, "hello", false),
        (21, Clan, "hello", true),
        (30, Trade, "fix", true),
        (40, Trade, "fix", false),
        (50, Trade, "fix", true),
        (60, Global, "hello", true),
        (70, Global, "hello", true),
        (80, Dm, "psst", true),
        (90, Dm, "psst", false),
    ] {
        assert_eq!(sounds(t, channel, text), wanted, "{t} {text}");
    }
}

#[test]
fn attention_is_live_only_and_all_clears_dots() {
    let mut c = account();
    c.handle(now(0), settings(Layout::default()));
    c.handle(now(0), select(View::Inbox));
    let row = msg(Trade, "a <b>F&#105;xer</b>");
    let effects = c.handle(now(0), connect(1, vec![row.clone()]));
    assert_eq!(effects.len(), 1);
    assert!(c.section().mentions.is_empty());
    assert!(c.rows[0].row.keyword);
    for (t, ping) in [(1, true), (2, false), (5, false)] {
        let effects = c.handle(now(t), live(row.clone()));
        assert!(effects.iter().any(|e| matches!(e, Effect::AutoAppear)));
        assert!(effects.iter().any(|e| matches!(e, Effect::Update(body) if matches!(**body,UpdateBody::Action{value:UiAction::Activity}))));
        assert_eq!(
            effects
                .iter()
                .any(|e| matches!(e, Effect::Update(body) if matches!(**body,UpdateBody::Action{value:UiAction::Sound{cue:Cue::Notification}}))),
            ping
        );
    }
    c.handle(now(5), live(msg(Clan, "prefix")));
    assert_eq!(c.section().mentions.len(), 3);
    assert_eq!(c.section().jump, Some(Id(2)));
    let effects = c.handle(now(5), jump(Id(2)));
    assert!(matches!(
        effects.last(),
        Some(Effect::Update(body)) if matches!(**body,UpdateBody::Action{value:UiAction::Center { key: Id(2) }})
    ));
    assert!(c.section().mentions.is_empty());
    assert_eq!(c.section().jump, Some(Id(3)));
    c.handle(now(5), jump(Id(3)));
    assert_eq!(c.section().jump, Some(Id(4)));
    c.handle(now(6), Event::Global);
    c.handle(now(6), select(View::Channel { id: Trade }));
    assert_eq!(c.section().jump, None);
    c.handle(now(6), Event::Global);
    assert!(c.section().mentions.is_empty());
    assert_eq!(c.section().dots, [Clan]);
    c.handle(now(6), select(View::Combined));
    assert!(c.section().dots.is_empty());
    c.handle(now(6), live(msg(Clan, "hello")));
    assert!(c.section().dots.is_empty());
    let mut layout = Layout::default();
    layout.ignored_senders.insert("Peer".into());
    assert!(matches!(
        &c.handle(now(7), settings(layout))[..],
        [Effect::Snapshot]
    ));
    assert!(c.rows().is_empty());
    assert!(c.section().dots.is_empty());
    assert!(c.handle(now(8), live(row)).is_empty());
    c.handle(now(8), live(msg(Channel::Alert, "fix")));
    assert_eq!(c.rows().len(), 1);
}

#[test]
fn help_opens_here_alone_and_goes_to_the_relay_with_a_group() {
    let c = account();
    let route = |text: &str| c.resolve(c.view.clone(), text.into()).0.route;
    assert_eq!(route("/help"), Route::Help);
    for text in ["/help style", "/codes", "/mute Peer 1h spam"] {
        assert!(
            matches!(route(text), Route::Command { peer: None, .. }),
            "{text}"
        );
    }
}

#[test]
fn whisper_route_is_fenced_by_preview_and_private_audience() {
    let mut c = account();
    c.handle(now(0), connect(1, vec![msg(Dm, "history")]));
    assert!(c.last_peer.is_none());
    c.handle(now(1), live(msg(Dm, "hello")));
    let stale = submit(&c, "/re hi");
    let mut other = msg(Dm, "next");
    other.sender = "peer".into();
    c.handle(now(2), live(other));
    assert!(matches!(
        &c.handle(now(2), stale)[..],
        [Effect::Submitted(Err(Code::WrongTarget))]
    ));
    c.handle(
        now(2),
        select(View::Whisper {
            peer: "peer".into(),
        }),
    );
    assert_eq!(c.section().unread, [Id(2)]);
    for line in [
        "/g leak",
        "/w Peer leak",
        "/en",
        "/w \"bad",
        "/pm peer /t leak",
    ] {
        assert!(matches!(
            c.resolve(c.view.clone(), line.into()).0.route,
            Route::Unavailable { .. }
        ));
    }
    c.handle(now(3), Event::Global);
    let effects = c.handle(now(3), submit(&c, " /PM \"Two Words\" hello "));
    let (op, out) = written(&effects);
    assert_eq!(out.whisper_target.as_deref(), Some("Two Words"));
    assert_eq!(out.message, "hello");
    assert!(
        !c.handle(now(4), done(op))
            .iter()
            .any(|e| matches!(e, Effect::ReturnFocus))
    );
}

#[test]
fn queue_is_bounded_paced_and_only_unwritten_retries() {
    let mut c = account();
    for i in 0..51 {
        c.handle(now(0), submit(&c, &i.to_string()));
    }
    c.handle(now(0), submit(&c, "/t shortcut"));
    assert_eq!(c.section().queued, 50);
    let effects = c.handle(now(1), connect(1, vec![]));
    let (op, message) = written(&effects);
    assert_eq!(message.message, "1");
    c.handle(now(1), done(op));
    let next = c.next_deadline().unwrap();
    assert_eq!(next, now(2).mono);
    let effects = c.handle(
        Now {
            mono: next,
            ..now(2)
        },
        Event::Tick,
    );
    let (operation, _) = written(&effects);
    c.handle(
        now(2),
        Event::Completed {
            operation,
            result: Err(Code::Unwritten),
        },
    );
    assert!(c.next_deadline().unwrap() > now(300).mono);
    c.handle(now(3), lost());
    let effects = c.handle(now(4), connect(2, vec![]));
    assert_eq!(written(&effects).1.message, "2");
    let lost = c.handle(now(4), Event::Lost { socket: Id(2) });
    assert!(has_notice(&lost, Code::DeliveryUnconfirmed));
    assert_eq!(c.draft(&c.view).text, "/t shortcut");
    assert_eq!(c.section().queued, 48);
    let expiry = c.next_deadline().unwrap();
    assert!(expiry > now(300).mono);
    c.handle(
        Now {
            mono: expiry,
            ..now(300)
        },
        Event::Tick,
    );
    assert_eq!(c.next_deadline(), None);
    assert_eq!(c.section().queued, 0);
}

#[test]
fn a_sleep_drops_old_messages_and_warns_after_the_connection() {
    let mut c = account();
    c.handle(now(0), connect(1, vec![]));
    c.handle(now(10), Event::Lost { socket: Id(1) });
    c.handle(now(11), submit(&c, "old"));
    let woken = |seconds| Now {
        unix_ms: 3_600_000,
        ..now(seconds)
    };
    c.handle(woken(12), Event::Resumed);
    assert_eq!(c.section().queued, 0);
    let connected = c.handle(woken(13), connect(2, vec![]));
    assert!(has_notice(&connected, Code::MissedMessages));

    c.handle(woken(14), Event::Resumed);
    c.handle(woken(14), Event::Lost { socket: Id(2) });
    let connected = c.handle(woken(15), connect(3, vec![]));
    assert!(has_notice(&connected, Code::MissedMessages));
    c.handle(woken(16), Event::Lost { socket: Id(3) });
    let connected = c.handle(woken(17), connect(4, vec![]));
    assert!(!has_notice(&connected, Code::MissedMessages));
}

#[test]
fn delivery_keeps_newer_draft_and_matches_decoded_echo() {
    let mut c = account();
    c.handle(now(0), connect(1, vec![]));
    let effects = c.handle(now(1), submit(&c, "A & B"));
    let (op, _) = written(&effects);
    c.handle(
        now(1),
        Event::Edit(DraftEdit {
            view: c.view.clone(),
            text: "new".into(),
        }),
    );
    c.handle(now(2), done(op));
    assert!(c.rows.is_empty());
    assert_eq!(c.draft(&c.view).text, "new");
    c.handle(now(3), live(msg(Global, "A &amp; B")));
    assert!(c.handle(now(4), lost()).is_empty());
    c.handle(now(5), connect(2, vec![]));
    let effects = c.handle(now(5), submit(&c, "/en"));
    let (op, out) = written(&effects);
    assert_eq!(out.message, "Eviction Notice event on this server.");
    c.handle(now(6), done(op));
    c.handle(now(7), Event::Lost { socket: Id(2) });
    assert_eq!(c.draft(&c.view).text, "/en");
}

fn bridge(in_world: bool, sendable: Vec<Channel>) -> Event {
    Event::Bridge {
        socket: Some(Id(1)),
        own_name: Some("Self".into()),
        sendable,
        in_world,
    }
}
fn server_default() -> Chat {
    let mut c = account();
    let layout = Layout {
        default_key: Some(Server),
        ..Default::default()
    };
    c.handle(now(0), settings(layout));
    c.handle(now(0), Event::Game(true));
    c
}

#[test]
fn server_default_opens_with_each_world_and_keeps_a_draft() {
    let mut c = server_default();
    c.handle(now(1), connect(1, vec![msg(Server, "old")]));
    assert_eq!(c.view, View::Combined);
    c.handle(now(2), bridge(true, vec![Server]));
    assert_eq!(c.view, View::Channel { id: Server });
    assert_eq!(c.game_error(Server), None);
    c.handle(
        now(2),
        Event::Bridge {
            socket: None,
            own_name: None,
            sendable: vec![],
            in_world: true,
        },
    );
    assert_eq!(c.game_error(Server), Some(Code::NoBridge));
    assert!(matches!(
        &c.handle(now(2), submit(&c, "hey"))[..],
        [Effect::Submitted(Err(Code::NoBridge))]
    ));
    c.handle(now(3), Event::Game(false));
    assert!(c.rows.is_empty());
    assert_eq!(c.game_error(Server), Some(Code::GameNotRunning));
    assert_eq!(c.draft(&c.view).text, "hey");

    let trade = View::Channel { id: Trade };
    for (typing, expected) in [(false, View::Channel { id: Server }), (true, trade.clone())] {
        c.handle(now(4), select(trade.clone()));
        c.handle(now(4), Event::Game(false));
        c.handle(now(4), Event::Game(true));
        if typing {
            c.drafts.insert(trade.clone(), "typing".into());
        }
        c.handle(now(5), bridge(true, vec![Server]));
        assert_eq!(c.view, expected);
    }
}

#[test]
fn server_and_local_leave_in_the_main_menu_and_return_with_the_world() {
    let mut c = account();
    let server = View::Channel { id: Server };
    let trade = View::Channel { id: Trade };
    c.handle(now(0), Event::Game(true));
    let rows = [Server, Local, Party].map(|id| msg(id, "old")).to_vec();
    c.handle(now(1), connect(1, rows));
    assert_eq!(c.section().revealed, [Party]);
    c.handle(now(2), bridge(true, vec![Server]));
    assert_eq!(c.section().revealed, [Local, Party, Server]);

    c.handle(now(3), select(server.clone()));
    c.handle(now(4), bridge(false, vec![Server]));
    assert_eq!(
        (&c.view, c.section().revealed),
        (&View::Combined, vec![Party])
    );
    c.handle(now(5), bridge(true, vec![Server]));
    assert_eq!(c.view, server);

    c.handle(now(6), bridge(false, vec![Server]));
    c.handle(now(7), select(trade.clone()));
    c.handle(now(8), bridge(true, vec![Server]));
    assert_eq!(c.view, trade);
}

#[test]
fn a_channel_stays_without_a_world_while_the_player_types_in_it() {
    let mut c = account();
    let server = View::Channel { id: Server };
    c.handle(now(0), Event::Game(true));
    c.handle(now(1), connect(1, vec![]));
    c.handle(now(2), bridge(true, vec![Server]));
    c.handle(now(3), select(server.clone()));
    c.drafts.insert(server.clone(), "hello wor".into());
    c.handle(now(4), bridge(false, vec![Server]));
    assert_eq!((&c.view, c.section().revealed), (&server, vec![Server]));
    c.handle(now(5), select(View::Combined));
    assert!(c.section().revealed.is_empty());
}

#[test]
fn validate_final_body_and_fence_completion_across_accounts() {
    let mut c = account();
    c.handle(now(0), connect(1, vec![]));
    let line = format!("/t {}", "é".repeat(300));
    assert!(matches!(
        &c.handle(now(1), submit(&c, &format!("{line}x")))[..],
        [Effect::Submitted(Err(Code::TooLong))]
    ));
    let effects = c.handle(now(2), submit(&c, &line));
    let (op, out) = written(&effects);
    assert_eq!(out.channel, Trade);
    let reset = c.handle(
        now(3),
        Event::Account {
            generation: Id(2),
            active: true,
        },
    );
    assert!(matches!(
        reset.as_slice(),
        [Effect::Snapshot, Effect::Submitted(Err(Code::Stale))]
    ));
    assert!(c.handle(now(4), done(op)).is_empty());
    assert!(c.drafts().is_empty());
    assert!(c.handle(now(4), live(msg(Global, "late"))).is_empty());
    assert!(
        page(&Target::Wiki {
            term: Some("A/B? #".into())
        })
        .unwrap()
        .ends_with("/A%2FB%3F%20%23")
    );
}

#[test]
fn the_row_keeps_the_saved_order_and_hides_channels_without_a_player() {
    let mut c = account();
    assert_eq!(c.tabs(), [Global, Channel::Event, Trade, Clan]);
    let mut layout = Layout {
        order: vec![Channel::Party, Clan, Trade, Global],
        ..Default::default()
    };
    layout.hidden.insert(Global);
    c.handle(now(0), settings(layout.clone()));
    assert_eq!(c.tabs(), [Clan, Trade, Channel::Event]);
    c.handle(now(1), connect(1, vec![msg(Channel::Party, "hey")]));
    assert_eq!(c.tabs(), [Channel::Party, Clan, Trade, Channel::Event]);
    assert_eq!(c.view, View::Combined);
    c.handle(now(2), Event::Cycle { backward: false });
    assert_eq!(c.view, View::Channel { id: Channel::Party });
    layout.hidden.extend(c.tabs());
    c.handle(now(3), settings(layout));
    assert_eq!(c.view, View::Combined);
    c.handle(now(4), Event::Global);
    assert_eq!(c.view, View::Combined);
    c.handle(now(5), Event::Cycle { backward: true });
    assert_eq!(c.view, View::Inbox);
}

#[test]
fn all_channels_send_to_global_and_an_alert_reaches_every_channel() {
    let mut c = account();
    c.handle(now(0), connect(1, vec![]));
    let effects = c.handle(now(1), submit(&c, "hello"));
    let (operation, message) = written(&effects);
    assert_eq!((message.channel, c.view.clone()), (Global, View::Combined));
    c.handle(now(1), done(operation));
    let effects = c.handle(now(2), submit(&c, "/t sell"));
    assert_eq!(written(&effects).1.channel, Trade);
    assert_eq!(c.view, View::Combined);

    let active = |effects: Vec<Effect>| {
        effects.iter().any(|e| {
            matches!(e, Effect::Update(body)
                if matches!(**body, UpdateBody::Action { value: UiAction::Activity }))
        })
    };
    c.handle(now(3), select(View::Channel { id: Global }));
    assert!(!active(c.handle(now(3), live(msg(Trade, "other")))));
    assert!(active(
        c.handle(now(3), live(msg(Channel::Alert, "restart")))
    ));
    c.handle(now(4), select(View::Inbox));
    assert!(!active(
        c.handle(now(4), live(msg(Channel::Alert, "restart")))
    ));
}

#[test]
fn commands_keep_inner_text_and_notice_contains_only_verb() {
    let mut c = account();
    c.handle(now(0), connect(1, vec![]));
    let line = "  /Unknown  private arguments ";
    let effects = c.handle(now(1), submit(&c, line));
    let (op, message) = written(&effects);
    assert_eq!(message.message, line.trim());
    let effects = c.handle(now(2), done(op));
    assert!(effects.iter().any(|e|matches!(e,Effect::Update(body) if matches!(&**body,UpdateBody::Action{value:UiAction::Notice{code:Code::SentCommand,verb:Some(verb)}} if verb=="/Unknown"))));
    let effects = c.handle(now(3), submit(&c, "hello"));
    c.handle(now(4), done(written(&effects).0));
    assert!(c.handle(now(14), lost()).is_empty());
    assert!(c.drafts().is_empty());
}
