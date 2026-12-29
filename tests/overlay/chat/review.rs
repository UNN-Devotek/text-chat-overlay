use super::*;
use Channel::Party;

pub(super) fn has_notice(effects: &[Effect], expected: Code) -> bool {
    effects.iter().any(|effect|matches!(effect,Effect::Update(body) if matches!(**body,UpdateBody::Action{value:UiAction::Notice{code,..}} if code==expected)))
}

#[test]
fn lost_flush_restores_draft_without_retry_or_expiring_in_flight() {
    let mut c = account();
    c.handle(now(0), submit(&c, "first"));
    c.handle(now(1), submit(&c, "second"));
    let effects = c.handle(now(2), connect(1, vec![]));
    let (op, _) = written(&effects);
    let expiry = c.next_deadline().unwrap();
    assert!(expiry > now(301).mono);
    c.handle(
        Now {
            mono: expiry,
            ..now(301)
        },
        Event::Tick,
    );
    assert_eq!(c.section().queued, 1);
    assert_eq!(c.next_deadline(), None);
    let effects = c.handle(now(302), lost());
    assert!(has_notice(&effects, Code::DeliveryUnconfirmed));
    assert_eq!(c.draft(&c.view).text, "first");
    assert_eq!(c.section().queued, 0);
    assert!(c.handle(now(303), done(op)).is_empty());
}

#[test]
fn a_message_sent_while_the_queue_drains_waits_its_turn() {
    let mut c = account();
    c.handle(now(0), submit(&c, "first"));
    c.handle(now(0), submit(&c, "second"));
    let effects = c.handle(now(1), connect(1, vec![]));
    let (op, _) = written(&effects);
    let effects = c.handle(now(1), submit(&c, " third "));
    assert!(matches!(
        effects.iter().find(|e| matches!(e, Effect::Submitted(_))),
        Some(Effect::Submitted(Ok(Submission::Queued)))
    ));
    c.handle(now(1), done(op));
    for (time, text) in [(2, "second"), (3, "third")] {
        let effects = c.handle(now(time), Event::Tick);
        let (op, message) = written(&effects);
        assert_eq!(message.message, text);
        c.handle(now(time), done(op));
    }
    let effects = c.handle(now(4), submit(&c, "direct"));
    assert_eq!(written(&effects).1.message, "direct");
}

#[test]
fn an_uncertain_queued_write_returns_to_the_composer() {
    let mut c = account();
    c.handle(now(0), submit(&c, "first"));
    c.handle(now(0), submit(&c, "second"));
    let effects = c.handle(now(1), connect(1, vec![]));
    let effects = c.handle(
        now(1),
        Event::Completed {
            operation: written(&effects).0,
            result: Err(Code::Uncertain),
        },
    );
    assert!(has_notice(&effects, Code::Uncertain));
    assert_eq!(c.draft(&c.view).text, "first");
    assert_eq!(c.section().queued, 1);
}

#[test]
fn outage_notice_only_after_thirty_seconds() {
    let mut c = account();
    c.handle(now(0), connect(1, vec![]));
    c.handle(now(1), lost());
    assert!(!has_notice(
        &c.handle(now(31), connect(2, vec![])),
        Code::MissedMessages
    ));
    c.handle(now(32), Event::Lost { socket: Id(2) });
    assert!(has_notice(
        &c.handle(now(63), connect(3, vec![])),
        Code::MissedMessages
    ));
}

#[test]
fn ignored_game_row_reveals_on_unignore_and_links_require_visible_row() {
    let mut c = account();
    let mut layout = Layout {
        default_key: Some(Party),
        ..Default::default()
    };
    layout.ignored_senders.insert("Peer".into());
    c.handle(now(0), settings(layout.clone()));
    let mut row = msg(Party, "https://example.org/path");
    row.sender = "Pe\u{202e}er".into();
    c.handle(now(1), connect(1, vec![row]));
    assert!(c.section().revealed.is_empty());
    assert_eq!(c.view, View::Combined);
    assert_eq!(c.link(Id(1), 0), None);
    layout.ignored_senders.clear();
    c.handle(now(2), settings(layout));
    assert_eq!(c.view, View::Channel { id: Party });
    assert_eq!(c.link(Id(1), 0), Some("https://example.org/path"));
    assert_eq!(c.link(Id(1), 1), None);
    assert_eq!(c.link(Id(2), 0), None);
}

#[test]
fn display_strips_directional_controls_without_merging_identities() {
    let mut c = account();
    c.handle(now(0), connect(1, vec![]));
    let mut dm = msg(Dm, "ok");
    dm.sender = "Pe\u{202e}er".into();
    dm.tag = Some("<font>[M\u{200f}OD]</font>".into());
    let effects = c.handle(now(1), live(dm.clone()));
    assert!(
        matches!(&effects[0],Effect::Update(body) if matches!(&**body,UpdateBody::Feed{append,..} if append[0].sender=="Peer"))
    );
    let row = &c.rows()[0];
    assert_eq!(row.tag.as_deref(), Some("[MOD]"));
    assert_eq!(row.peer.as_ref(), Some(&dm.sender));
    let view = c.view.clone();
    c.handle(
        now(2),
        Event::Edit(DraftEdit {
            view: view.clone(),
            text: "/re hi".into(),
        }),
    );
    assert!(matches!(c.draft(&view).route,Route::Message{peer:Some(peer),..} if peer==dm.sender));
    let mut layout = Layout::default();
    layout.ignored_senders.insert("Peer".into());
    let effects = c.handle(now(3), settings(layout));
    assert!(c.rows().is_empty());
    assert!(effects.iter().any(|e|matches!(e,Effect::Update(body) if matches!(&**body,UpdateBody::Draft{value} if value.route==Route::Unavailable{reason:Code::NoReplyPeer}))));
}

#[test]
fn the_inbox_takes_no_message() {
    let mut c = account();
    c.handle(now(0), select(View::Inbox));
    assert!(matches!(
        c.handle(now(0), submit(&c, "hello")).as_slice(),
        [Effect::Submitted(Err(Code::ReadOnly))]
    ));
    assert!(c.drafts().is_empty());
}

#[test]
fn wiki_term_stays_in_one_path_segment() {
    let wiki = |term: &str| {
        page(&Target::Wiki {
            term: Some(term.into()),
        })
    };
    assert_eq!(
        wiki(" a/b ?#% ").as_deref(),
        Some("https://fallout.wiki/wiki/Special:Search/a%2Fb%20%3F%23%25")
    );
    assert_eq!(wiki(" "), page(&Target::Wiki { term: None }));
    assert_eq!(
        page(&Target::Register).as_deref(),
        Some("https://www.fo76.chat/#reg")
    );
    for invalid in ["..", ".", "a\nb"] {
        assert!(wiki(invalid).is_none());
    }
}

#[test]
fn a_refused_write_keeps_the_queued_message() {
    for (refusal, retry) in [(Code::Busy, Some(now(2).mono)), (Code::Unwritten, None)] {
        let mut c = account();
        c.handle(now(0), submit(&c, "waiting"));
        let (operation, _) = written(&c.handle(now(1), connect(1, vec![])));
        let result = Err(refusal);
        c.handle(now(1), Event::Completed { operation, result });
        assert_eq!(c.section().queued, 1);
        assert_eq!(c.next_deadline().filter(|at| *at < now(300).mono), retry);
        c.handle(now(3), lost());
        let again = c.handle(now(4), connect(2, vec![]));
        assert_eq!(written(&again).1.message, "waiting");
    }
}

#[test]
fn an_opened_channel_does_not_move_a_typing_player() {
    let mut c = account();
    let party = View::Channel { id: Party };
    let layout = Layout {
        default_key: Some(Party),
        ..Default::default()
    };
    c.handle(now(0), settings(layout.clone()));
    c.handle(now(0), connect(1, vec![]));
    c.store(&View::Combined, "typing");
    c.handle(now(1), live(msg(Party, "hey")));
    assert_eq!(c.view, View::Combined);
    c.store(&View::Combined, "");
    c.handle(now(2), live(msg(Channel::Local, "hey")));
    c.handle(now(2), settings(layout.clone()));
    assert_eq!(c.view, View::Combined);

    let mut c = account();
    c.handle(now(0), settings(layout));
    c.handle(now(0), connect(1, vec![msg(Party, "hey")]));
    assert_eq!(c.view, party);
}
