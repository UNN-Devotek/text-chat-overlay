use super::*;

fn whisper(sender: &str, target: &str, text: &str) -> IncomingMessage {
    IncomingMessage {
        sender: sender.into(),
        whisper_target: Some(target.into()),
        ..msg(Dm, text)
    }
}
fn untargeted(sender: &str, text: &str) -> IncomingMessage {
    IncomingMessage {
        sender: sender.into(),
        ..msg(Dm, text)
    }
}
fn own(text: &str) -> Event {
    live(IncomingMessage {
        sender: "Me".into(),
        ..msg(Global, text)
    })
}
fn game_name(name: &str) -> Event {
    Event::Bridge {
        socket: None,
        own_name: Some(name.into()),
        sendable: vec![],
    }
}
fn peers(c: &Chat) -> Vec<String> {
    c.rows().into_iter().filter_map(|row| row.peer).collect()
}
fn send(c: &mut Chat, at: u64, text: &str) {
    let effects = c.handle(now(at), submit(c, text));
    c.handle(now(at), done(written(&effects).0));
}

#[test]
fn a_whisper_belongs_to_the_other_player() {
    let mut c = account();
    c.handle(now(0), connect(1, vec![]));
    c.handle(now(1), live(whisper("Friend", "Me", "hey")));
    assert_eq!(
        (peers(&c), c.section().unread.len()),
        (vec!["Friend".into()], 1)
    );
    send(&mut c, 2, "/w friend hi there");
    c.handle(now(2), live(whisper("Friend", "Me", "hi there")));
    assert!(!c.is_own("Friend"));
    let effects = c.handle(now(3), live(whisper("Me", "Friend", "hi there")));
    assert!(!effects.iter().any(|e| matches!(e, Effect::Snapshot)));
    assert!(c.is_own("me "));
    assert_eq!(peers(&c), ["Friend"; 3]);
    assert_eq!(c.section().unread.len(), 2);
}

#[test]
fn an_echo_without_a_target_belongs_to_the_player_it_was_sent_to() {
    for named in [true, false] {
        let mut c = account();
        c.handle(now(0), Event::Game(true));
        c.handle(now(0), connect(1, vec![]));
        if named {
            c.handle(now(0), game_name("Me"));
        }
        send(&mut c, 1, "/w Friend hi");
        c.handle(now(1), live(untargeted("Friend", "hi")));
        c.handle(now(1), live(untargeted("Me", "hi")));
        assert_eq!(peers(&c), ["Friend"; 2]);
        assert_eq!(c.last_peer.as_deref(), Some("Friend"));
        assert_eq!(c.section().unread, [Id(1)]);
        send(&mut c, 2, "/w me note");
        c.handle(now(2), live(untargeted("Me", "note")));
        assert_eq!(peers(&c), ["Friend", "Friend", "me"]);
    }
}

#[test]
fn an_echo_teaches_a_relay_name_that_differs_from_the_name_in_the_game() {
    let mut c = account();
    c.handle(now(0), Event::Game(true));
    c.handle(now(0), connect(1, vec![]));
    c.handle(now(0), game_name("InGame"));
    send(&mut c, 1, "/w Friend hi");
    c.handle(now(1), live(untargeted("OnRelay", "hi")));
    assert_eq!(peers(&c), ["Friend"]);
    assert!(c.section().unread.is_empty());
    send(&mut c, 2, "/w Friend again");
    c.handle(now(2), live(untargeted("Stranger", "again")));
    assert_eq!(peers(&c), ["Friend", "Stranger"]);
}

#[test]
fn another_sender_cannot_acknowledge_a_write_after_the_relay_name_is_known() {
    for (draft, other) in [
        ("same public text", msg(Global, "same public text")),
        (
            "/w Friend same private text",
            whisper("Other", "Friend", "same private text"),
        ),
    ] {
        let mut c = account();
        c.handle(now(0), connect(1, vec![]));
        send(&mut c, 1, "/w Friend establish");
        c.handle(now(1), live(whisper("Me", "Friend", "establish")));
        send(&mut c, 2, draft);
        c.handle(now(2), live(other));
        assert!(has_notice(
            &c.handle(now(3), lost()),
            Code::DeliveryUnconfirmed
        ));
        assert_eq!(c.draft(&c.view).text, draft);
        assert!(!c.is_own("Other"));
    }
}

#[test]
fn an_echo_matches_the_sent_text_with_and_without_its_markup() {
    for text in ["a <b>b</b>", "wave <:wave:12>", "I <3 it"] {
        let mut c = account();
        c.handle(now(0), Event::Game(true));
        c.handle(now(0), connect(1, vec![]));
        c.handle(now(0), game_name("Me"));
        send(&mut c, 1, &format!("/w Friend {text}"));
        c.handle(now(1), live(untargeted("Me", text)));
        send(&mut c, 2, &format!("/w Friend {text}"));
        let escaped = text.replace('<', "&lt;").replace('>', "&gt;");
        c.handle(now(2), live(untargeted("Me", &escaped)));
        assert_eq!(peers(&c), ["Friend"; 2], "{text}");
        assert!(!has_notice(
            &c.handle(now(3), lost()),
            Code::DeliveryUnconfirmed
        ));
    }
}

#[test]
fn each_of_several_sent_messages_waits_for_its_own_echo() {
    let mut c = account();
    c.handle(now(0), Event::Game(true));
    c.handle(now(0), connect(1, vec![]));
    c.handle(now(0), game_name("Me"));
    send(&mut c, 1, "/w Friend one");
    send(&mut c, 1, "/w Other two");
    send(&mut c, 2, "three");
    c.handle(now(2), live(untargeted("Me", "one")));
    c.handle(now(2), live(untargeted("Me", "two")));
    assert_eq!(peers(&c), ["Friend", "Other"]);
    assert!(has_notice(
        &c.handle(now(3), lost()),
        Code::DeliveryUnconfirmed
    ));
    assert_eq!(c.draft(&c.view).text, "three");
}

#[test]
fn disconnect_restores_the_latest_unconfirmed_draft_in_each_empty_composer() {
    let mut c = account();
    c.handle(now(0), connect(1, vec![]));
    send(&mut c, 1, "older");
    send(&mut c, 2, "newer");
    let trade = View::Channel { id: Trade };
    c.handle(now(3), select(trade.clone()));
    send(&mut c, 4, "trade draft");
    let clan = View::Channel { id: Clan };
    c.handle(now(5), select(clan.clone()));
    send(&mut c, 6, "clan draft");
    c.handle(
        now(7),
        Event::Edit(DraftEdit {
            view: clan.clone(),
            text: "keep editing".into(),
        }),
    );
    assert!(has_notice(
        &c.handle(now(8), lost()),
        Code::DeliveryUnconfirmed
    ));
    assert_eq!(c.draft(&View::Combined).text, "newer");
    assert_eq!(c.draft(&trade).text, "trade draft");
    assert_eq!(c.draft(&clan).text, "keep editing");
}

#[test]
fn an_own_whisper_to_an_unknown_player_opens_no_thread() {
    let mut c = account();
    c.handle(now(0), Event::Game(true));
    let old = vec![untargeted("Me", "old"), untargeted("Friend", "hey")];
    c.handle(now(0), connect(1, old));
    assert_eq!(peers(&c), ["Me", "Friend"]);
    let effects = c.handle(now(1), game_name("Me"));
    assert!(matches!(effects[0], Effect::Snapshot));
    c.handle(now(2), live(untargeted("Me", "from the game")));
    assert_eq!(peers(&c), ["Friend"]);
}

#[test]
fn whispers_sent_elsewhere_are_corrected_once_the_name_is_known() {
    for named in [game_name("me"), own("again")] {
        let mut c = account();
        c.handle(now(0), Event::Game(true));
        c.handle(now(0), connect(1, vec![whisper("Me", "Friend", "old")]));
        c.handle(now(1), live(whisper("Friend", "Me", "hey")));
        c.handle(now(2), live(whisper("Me", "Friend", "from the game")));
        assert_eq!(peers(&c), ["Me", "Friend", "Me"]);
        assert_eq!(c.last_peer.as_deref(), Some("Me"));
        send(&mut c, 3, "hello");
        c.handle(now(3), own("hello"));
        assert_eq!(peers(&c), ["Me", "Friend", "Me"]);
        send(&mut c, 3, "again");
        let effects = c.handle(now(3), named);
        assert!(matches!(effects[0], Effect::Snapshot));
        assert_eq!(peers(&c), ["Friend"; 3]);
        assert_eq!(c.last_peer.as_deref(), Some("Friend"));
        assert_eq!(c.section().unread, [Id(2)]);
    }
}

#[test]
fn a_whisper_without_an_own_side_belongs_to_its_sender() {
    let mut c = account();
    c.handle(now(0), Event::Game(true));
    c.handle(now(0), connect(1, vec![]));
    c.handle(now(1), game_name("Other account"));
    c.handle(now(1), live(whisper("Friend", "Me", "hey")));
    c.handle(now(1), game_name("Me"));
    c.handle(now(2), live(msg(Dm, "no target")));
    c.handle(now(3), live(whisper("Me", "Me", "note")));
    assert_eq!(peers(&c), ["Friend", "Peer", "Me"]);
}

#[test]
fn a_whisper_from_another_own_account_is_received() {
    let mut c = account();
    c.handle(now(0), Event::Game(true));
    c.handle(now(0), connect(1, vec![]));
    c.handle(now(1), game_name("Sibling"));
    c.handle(now(2), game_name("Me"));
    c.handle(now(3), live(whisper("Sibling", "Me", "hey")));
    assert_eq!(peers(&c), ["Sibling"]);
    assert_eq!(c.section().unread.len(), 1);
    send(&mut c, 4, "/w Sibling hi");
    c.handle(now(5), live(whisper("Me", "Sibling", "hi")));
    c.handle(now(6), live(whisper("Sibling", "Me", "bye")));
    assert_eq!(peers(&c), ["Sibling"; 3]);
    assert_eq!(c.last_peer.as_deref(), Some("Sibling"));
}

#[test]
fn a_name_in_the_game_does_not_replace_the_name_on_the_relay() {
    let mut c = account();
    c.handle(now(0), Event::Game(true));
    c.handle(now(0), connect(1, vec![]));
    send(&mut c, 1, "/w Friend hi");
    c.handle(now(2), live(whisper("Tester", "Friend", "hi")));
    c.handle(now(3), game_name("InGame"));
    c.handle(now(4), live(whisper("InGame", "Friend", "from the game")));
    assert_eq!(peers(&c), ["Friend"; 2]);
}

#[test]
fn the_same_public_text_of_another_player_does_not_hide_whispers() {
    let mut c = account();
    c.handle(now(0), connect(1, vec![]));
    send(&mut c, 1, "gg");
    c.handle(now(2), live(msg(Global, "gg")));
    c.handle(now(3), live(whisper("Peer", "Me", "hey")));
    send(&mut c, 4, "gg");
    c.handle(now(5), own("gg"));
    assert_eq!(peers(&c), ["Peer"]);
    assert_eq!(c.section().unread.len(), 1);
}

#[test]
fn an_ignored_player_is_no_reply_peer_after_a_correction() {
    let mut c = account();
    let mut layout = Layout::default();
    layout.ignored_senders.insert("Pest".into());
    c.handle(now(0), settings(layout));
    c.handle(now(0), Event::Game(true));
    c.handle(now(0), connect(1, vec![]));
    c.handle(now(1), live(whisper("Friend", "Me", "hey")));
    c.handle(now(2), live(whisper("Me", "Friend", "hi")));
    c.handle(now(3), live(whisper("Pest", "Me", "buy")));
    c.handle(now(4), game_name("Me"));
    assert_eq!(c.last_peer.as_deref(), Some("Friend"));
}

#[test]
fn the_first_own_message_does_not_mention_its_sender() {
    let mut c = account();
    c.handle(now(0), settings(Layout::default()));
    c.handle(now(0), connect(1, vec![]));
    send(&mut c, 1, "fix");
    c.handle(now(1), select(View::Channel { id: Trade }));
    c.handle(now(2), own("fix"));
    assert!(c.section().mentions.is_empty());
    c.handle(now(3), live(msg(Global, "fix")));
    assert_eq!(c.section().mentions.len(), 1);
}
