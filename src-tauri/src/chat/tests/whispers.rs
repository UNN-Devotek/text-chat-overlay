use super::*;

fn whisper(sender: &str, target: &str, text: &str) -> IncomingMessage {
    IncomingMessage {
        sender: sender.into(),
        whisper_target: Some(target.into()),
        ..msg(Dm, text)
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
    assert_eq!(c.name, None);
    let effects = c.handle(now(3), live(whisper("Me", "Friend", "hi there")));
    assert!(!effects.iter().any(|e| matches!(e, Effect::Snapshot)));
    assert_eq!(c.name.as_deref(), Some("Me"));
    assert_eq!(peers(&c), ["Friend"; 3]);
    assert_eq!(c.section().unread.len(), 2);
}

#[test]
fn whispers_sent_elsewhere_are_corrected_once_the_name_is_known() {
    let bridge = Event::Bridge {
        socket: None,
        own_name: Some("me".into()),
        names: vec![],
        sendable: vec![],
    };
    for named in [bridge, live(msg(Global, "hello"))] {
        let mut c = account();
        c.handle(now(0), Event::Game(true));
        c.handle(now(0), connect(1, vec![whisper("Me", "Friend", "old")]));
        c.handle(now(1), live(whisper("Friend", "Me", "hey")));
        c.handle(now(2), live(whisper("Me", "Friend", "from the game")));
        assert_eq!(peers(&c), ["Me", "Friend", "Me"]);
        assert_eq!(c.last_peer.as_deref(), Some("Me"));
        send(&mut c, 3, "hello");
        let named = match named {
            Event::Live { socket, message } => Event::Live {
                socket,
                message: IncomingMessage {
                    sender: "Me".into(),
                    ..message
                },
            },
            event => event,
        };
        let effects = c.handle(now(3), named);
        assert!(matches!(effects[0], Effect::Snapshot));
        assert_eq!(peers(&c), ["Friend"; 3]);
        assert_eq!(c.last_peer.as_deref(), Some("Friend"));
        assert_eq!(c.section().unread, [Id(2)]);
    }
}

#[test]
fn a_name_that_is_neither_sender_nor_target_is_ignored() {
    let mut c = account();
    c.handle(now(0), connect(1, vec![]));
    c.name = Some("Other account".into());
    c.handle(now(1), live(whisper("Friend", "Me", "hey")));
    c.name = Some("Me".into());
    c.handle(now(2), live(msg(Dm, "no target")));
    c.handle(now(3), live(whisper("Me", "Me", "note")));
    assert_eq!(peers(&c), ["Friend", "Peer", "Me"]);
}
