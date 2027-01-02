use super::*;
use crate::ids::Millis;

const PAGE: &str = "https://localhost/signin";

struct Harness {
    account: Account,
    now: Now,
}

impl Harness {
    fn new(setup: &Setup) -> Self {
        let now = Now {
            mono: Duration::ZERO,
            unix_ms: 0,
        };
        Self {
            account: Account::new(setup, Some(PAGE)),
            now,
        }
    }

    /// Started, one game folder found and both sources read.
    fn started(setup: &Setup, service: Option<Credential>, accounts: Vec<ModAccount>) -> Self {
        Self::new(setup).start(service, accounts)
    }

    fn start(mut self, service: Option<Credential>, accounts: Vec<ModAccount>) -> Self {
        let effects = self.send(Event::Started);
        let tag = tag_of(&effects, |effect| match effect {
            Effect::Discover { tag, .. } => Some(*tag),
            _ => None,
        });
        let effects = self.send(Event::Discovered {
            tag,
            installations: vec![game("/library/steamapps/common/Fallout76")],
        });
        self.finish_read(&effects, service, Some(accounts));
        self
    }

    /// Mod account 42 is selected and its token is `token-old`.
    fn with_mod_account() -> Self {
        Self::started(&Setup::default(), None, vec![entry(42, "token-old")])
    }

    fn send(&mut self, event: Event) -> Vec<Effect> {
        let effects = self.account.handle(self.now, event);
        let text = format!("{effects:?}");
        assert!(
            !text.contains("token-") && !text.contains("code-1"),
            "{text}"
        );
        effects
    }

    fn op(&mut self, op: AccountOp) -> Vec<Effect> {
        self.send(Event::Op { request: Id(9), op })
    }

    fn finish_read(
        &mut self,
        effects: &[Effect],
        service: Option<Credential>,
        accounts: Option<Vec<ModAccount>>,
    ) -> Vec<Effect> {
        let tag = tag_of(effects, |effect| match effect {
            Effect::Read { tag, .. } => Some(*tag),
            _ => None,
        });
        let reading = Reading { service, accounts };
        self.send(Event::Read { tag, reading })
    }

    fn finish_save(&mut self, effects: &[Effect], outcome: SaveOutcome) -> Vec<Effect> {
        let tag = tag_of(effects, |effect| match effect {
            Effect::Save { tag, .. } => Some(*tag),
            _ => None,
        });
        self.send(Event::Saved { tag, outcome })
    }

    fn renew(&mut self, id: u128, token: &str) -> Vec<Effect> {
        self.send(Event::Renewed {
            generation: self.account.generation(),
            credential: pair(id, token),
        })
    }

    /// Up to the request that the relay must answer.
    fn exchange(&mut self) -> Id {
        let attempt = attempt_of(&self.op(AccountOp::SignIn));
        self.send(Event::BrowserOpened {
            attempt,
            opened: true,
        });
        let effects = self.send(Event::BrowserReturned {
            attempt,
            grant: Some(grant()),
        });
        assert!(matches!(effects[..], [Effect::Exchange { .. }]));
        attempt
    }

    fn status(&self) -> AccountStatus {
        self.account.projection(true).status
    }
}

fn tag_of(effects: &[Effect], select: impl Fn(&Effect) -> Option<Id>) -> Id {
    effects
        .iter()
        .find_map(select)
        .unwrap_or_else(|| panic!("{effects:?}"))
}

fn attempt_of(effects: &[Effect]) -> Id {
    tag_of(effects, |effect| match effect {
        Effect::StartSignIn { attempt, .. } => Some(*attempt),
        _ => None,
    })
}

fn pair(id: u128, token: &str) -> Credential {
    Credential {
        id: PlayerId(id),
        name: Some("PlayerA".into()),
        token: token.into(),
        expires_ms: 100,
    }
}

fn unnamed(id: u128, token: &str) -> ModAccount {
    let credential = Credential {
        name: None,
        ..pair(id, token)
    };
    ModAccount {
        id: PlayerId(id),
        credential: Some(credential),
        registration: None,
    }
}

fn offered_name(effects: &[Effect]) -> Option<String> {
    effects.iter().find_map(|effect| match effect {
        Effect::Credential { credential, .. } => credential.as_ref()?.name.clone(),
        _ => None,
    })
}

fn named(id: u128, name: &str) -> Event {
    Event::Named {
        id: PlayerId(id),
        name: name.into(),
    }
}

fn entry(id: u128, token: &str) -> ModAccount {
    ModAccount {
        id: PlayerId(id),
        credential: Some(pair(id, token)),
        registration: None,
    }
}

#[test]
fn bridge_registration_waits_for_the_matching_token_and_hides_an_expired_code() {
    let pending = ModAccount {
        id: PlayerId(42),
        credential: Some(pair(42, "token-old")),
        registration: Some(Registration {
            code: "code-1".into(),
            expires_ms: 3000,
        }),
    };
    let other = entry(7, "token-other");
    let mut harness = Harness::started(
        &Setup::default(),
        None,
        vec![other.clone(), pending.clone()],
    );
    let account = harness.account.projection(true);
    assert_eq!(account.status, AccountStatus::Registering);
    assert_eq!(account.registration_code.as_deref(), Some("code-1"));
    assert!(!format!("{account:?}").contains("code-1"));
    assert!(harness.account.usable().is_none());

    harness.now = Now {
        mono: Duration::from_secs(4),
        unix_ms: 4000,
    };
    let read = harness.send(Event::Tick);
    harness.finish_read(&read, None, Some(vec![other.clone(), pending.clone()]));
    assert_eq!(harness.account.projection(true).registration_code, None);
    assert_eq!(harness.status(), AccountStatus::None);

    let read = harness.send(Event::Resumed);
    harness.finish_read(
        &read,
        None,
        Some(vec![other.clone(), entry(42, "token-old")]),
    );
    assert!(harness.account.usable().is_none());
    assert!(harness.account.selected.is_none());

    let read = harness.send(Event::Resumed);
    harness.finish_read(&read, None, Some(vec![other, entry(42, "token-new")]));
    assert_eq!(harness.account.usable().unwrap().id, PlayerId(42));
    assert_eq!(harness.status(), AccountStatus::Ready);
}

#[test]
fn an_already_expired_registration_does_not_block_a_valid_account() {
    let expired = ModAccount {
        id: PlayerId(7),
        credential: None,
        registration: Some(Registration {
            code: "code-1".into(),
            expires_ms: 1000,
        }),
    };
    let mut harness = Harness::new(&Setup::default());
    harness.now.unix_ms = 2000;
    let harness = harness.start(None, vec![expired, entry(42, "token-valid")]);
    assert_eq!(harness.account.usable().unwrap().id, PlayerId(42));
}

#[test]
fn missing_registration_code_shows_linking_guidance_even_with_another_account_connected() {
    let mut harness = Harness::with_mod_account();
    let mut pending = entry(7, "token-other");
    pending.credential = None;
    pending.registration = Some(Registration {
        code: "code-1".into(),
        expires_ms: 1000,
    });
    let read = harness.send(Event::Resumed);
    harness.finish_read(&read, None, Some(vec![entry(42, "token-old"), pending]));
    assert_eq!(harness.status(), AccountStatus::Registering);

    let read = harness.send(Event::Resumed);
    harness.finish_read(&read, None, Some(vec![entry(42, "token-old")]));
    assert_eq!(harness.status(), AccountStatus::None);
    assert_eq!(harness.account.usable().unwrap().id, PlayerId(42));
}

fn game(root: &str) -> Installation {
    let root = PathBuf::from(root);
    Installation {
        library: root.ancestors().nth(3).map(Into::into),
        root,
        running: false,
    }
}

fn grant() -> Grant {
    Grant {
        code: "code-1".into(),
        code_verifier: "code-1".into(),
    }
}

fn account(source: Source, id: u128) -> AccountRef {
    AccountRef {
        source,
        id: PlayerId(id),
    }
}

/// The credential offered last, as its token.
fn offered(effects: &[Effect]) -> Option<Option<&str>> {
    effects.iter().rev().find_map(|effect| match effect {
        Effect::Credential { credential, .. } => {
            Some(credential.as_ref().map(|held| held.token.expose_secret()))
        }
        _ => None,
    })
}

fn job(effects: &[Effect]) -> Option<&SaveJob> {
    effects.iter().find_map(|effect| match effect {
        Effect::Save { job, .. } => Some(job),
        _ => None,
    })
}

fn switched(effects: &[Effect]) -> Option<bool> {
    effects.iter().find_map(|effect| match effect {
        Effect::Switched { keep_socket, .. } => Some(*keep_socket),
        _ => None,
    })
}

fn has_notice(effects: &[Effect], code: Code) -> bool {
    effects
        .iter()
        .any(|effect| matches!(effect, Effect::Notice(found) if *found == code))
}

fn answer(effects: &[Effect]) -> Option<Result<(), Code>> {
    effects.iter().find_map(|effect| match effect {
        Effect::Reply { result, .. } => Some(*result),
        _ => None,
    })
}

#[test]
fn selects_the_service_account_first_and_a_sole_mod_account_second() {
    let accounts = || vec![entry(42, "token-old")];
    let both = Harness::started(&Setup::default(), Some(pair(7, "token-other")), accounts());
    assert_eq!(both.account.selected, Some(account(Source::Service, 7)));
    let sole = Harness::with_mod_account();
    assert_eq!(sole.account.selected, Some(account(Source::Mod, 42)));

    let setup = Setup {
        signed_out: true,
        ..Setup::default()
    };
    let signed_out = Harness::started(&setup, Some(pair(7, "token-other")), accounts());
    assert_eq!(signed_out.account.selected, None);
    assert_eq!(signed_out.status(), AccountStatus::SignedOut);
}

#[test]
fn a_relay_without_a_sign_in_page_gets_no_service_account() {
    let setup = Setup {
        active_account: Some(account(Source::Service, 7)),
        ..Setup::default()
    };
    let mut harness = Harness::new(&setup);
    harness.account = Account::new(&setup, None);
    let harness = harness.start(Some(pair(7, "token-other")), vec![entry(42, "token-old")]);
    assert_eq!(harness.account.selected, Some(account(Source::Mod, 42)));
}

#[test]
fn the_account_with_the_newest_sign_in_is_selected_until_the_game_shows_another() {
    let malformed = ModAccount {
        id: PlayerId(3),
        credential: None,
        registration: None,
    };
    let renewed = ModAccount {
        id: PlayerId(42),
        credential: Some(Credential {
            expires_ms: 200,
            ..pair(42, "token-new")
        }),
        registration: None,
    };
    let accounts = vec![malformed, renewed, entry(50, "token-old")];
    let mut harness = Harness::started(&Setup::default(), None, accounts);
    assert_eq!(harness.account.selected, Some(account(Source::Mod, 42)));

    for (id, expected) in [
        (3, None),
        (7, None),
        (50, Some(Some("token-old"))),
        (50, None),
    ] {
        assert_eq!(
            offered(&harness.send(named(id, "PlayerA"))),
            expected,
            "{id}"
        );
    }
    assert_eq!(harness.account.selected, Some(account(Source::Mod, 50)));
}

#[test]
fn retry_ends_a_sign_out() {
    let mut harness = Harness::with_mod_account();
    let effects = harness.op(AccountOp::SignOut);
    let tag = tag_of(&effects, |effect| match effect {
        Effect::DeleteService { tag } => Some(*tag),
        _ => None,
    });
    harness.send(Event::ServiceDeleted { tag, deleted: true });
    assert_eq!(harness.status(), AccountStatus::SignedOut);
    let retry = harness.op(AccountOp::Retry);
    assert!(matches!(
        retry[0],
        Effect::SaveSetup {
            signed_out: false,
            ..
        }
    ));
    harness.finish_read(&retry, None, Some(vec![entry(42, "token-old")]));
    assert_eq!(harness.status(), AccountStatus::Ready);
}

#[test]
fn a_mod_account_connects_only_with_a_name() {
    let mut harness = Harness::started(&Setup::default(), None, vec![unnamed(42, "token-old")]);
    assert_eq!(harness.status(), AccountStatus::NameNeeded);
    let entry = |harness: &Harness| harness.account.projection(true).name_entry;
    assert_eq!(entry(&harness), Some(String::new()));

    let other = harness.send(named(7, "Alt"));
    assert_eq!(offered(&other), None);
    let blank = harness.op(AccountOp::SetName { name: " ".into() });
    assert_eq!(answer(&blank), Some(Err(Code::Invalid)));

    let typed = harness.op(AccountOp::SetName {
        name: " PlayerB ".into(),
    });
    assert_eq!(offered_name(&typed).as_deref(), Some("PlayerB"));
    assert_eq!(answer(&typed), Some(Ok(())));
    assert_eq!(harness.status(), AccountStatus::Ready);
    assert_eq!(entry(&harness), None);
    let closed = harness.op(AccountOp::Retry);
    harness.finish_read(&closed, None, Some(vec![unnamed(42, "token-old")]));

    let seen = harness.send(named(42, "PlayerA"));
    assert_eq!(offered_name(&seen).as_deref(), Some("PlayerA"));
    let names = seen.iter().find_map(|effect| match effect {
        Effect::SaveSetup { names, .. } => Some(names.clone()),
        _ => None,
    });
    let expected = [
        (PlayerId(7), "Alt".into()),
        (PlayerId(42), "PlayerA".into()),
    ];
    assert_eq!(names, Some(expected.into()));
    assert!(harness.send(named(42, "PlayerA")).is_empty());

    // The renewal carries the name of the connection, which must not hide a later one.
    harness.renew(42, "token-new");
    let changed = harness.send(named(42, "PlayerC"));
    assert_eq!(offered_name(&changed).as_deref(), Some("PlayerC"));
}

#[test]
fn a_rejected_name_can_be_corrected_unless_the_token_file_has_it() {
    let reject = |harness: &mut Harness, name: &str| {
        let credential = Credential {
            name: Some(name.into()),
            ..pair(42, "token-old")
        };
        harness.send(Event::Rejected {
            generation: harness.account.generation(),
            credential,
            code: AuthErrorCode::Invalid,
        });
        harness.account.projection(true)
    };
    let setup = Setup {
        names: [(PlayerId(42), "Wrong".into())].into(),
        ..Setup::default()
    };
    let mut harness = Harness::started(&setup, None, vec![unnamed(42, "token-old")]);
    let rejected = reject(&mut harness, "Wrong");
    assert_eq!(rejected.status, AccountStatus::Invalid);
    assert_eq!(rejected.name_entry.as_deref(), Some("Wrong"));
    assert_eq!(rejected.name.as_deref(), Some("Wrong"));
    let corrected = harness.op(AccountOp::SetName {
        name: "PlayerA".into(),
    });
    assert_eq!(offered_name(&corrected).as_deref(), Some("PlayerA"));

    let mut harness = Harness::with_mod_account();
    let rejected = reject(&mut harness, "PlayerA");
    assert_eq!(rejected.status, AccountStatus::Invalid);
    assert_eq!(rejected.name_entry, None);
    let refused = harness.op(AccountOp::SetName {
        name: "PlayerB".into(),
    });
    assert_eq!(answer(&refused), Some(Err(Code::Stale)));
}

#[test]
fn a_name_that_appears_in_the_token_file_wins() {
    let mut harness = Harness::started(&Setup::default(), None, vec![unnamed(42, "token-old")]);
    let resumed = harness.send(Event::Resumed);
    let read = harness.finish_read(&resumed, None, Some(vec![entry(42, "token-old")]));
    assert_eq!(offered_name(&read).as_deref(), Some("PlayerA"));
    assert_eq!(offered(&harness.send(named(42, "PlayerB"))), None);
}

#[test]
fn a_saved_account_that_is_gone_is_replaced() {
    let setup = Setup {
        active_account: Some(account(Source::Mod, 5)),
        ..Setup::default()
    };
    let harness = Harness::started(&setup, None, vec![entry(42, "token-old")]);
    assert_eq!(harness.account.selected, Some(account(Source::Mod, 42)));
    assert_eq!(harness.status(), AccountStatus::Ready);
}

#[test]
fn a_switch_waits_for_the_save_and_ends_late_renewals() {
    let mut harness = Harness::with_mod_account();
    let old_generation = harness.account.generation();
    let save = harness.renew(42, "token-new");
    assert_eq!(offered(&save), Some(Some("token-new")));

    let waiting = harness.op(AccountOp::SignOut);
    assert_eq!((switched(&waiting), answer(&waiting)), (None, None));
    assert_eq!(offered(&waiting), Some(None));
    let done = harness.finish_save(&save, SaveOutcome::Saved);
    assert_eq!(switched(&done), Some(false));

    let late = harness.send(Event::Renewed {
        generation: old_generation,
        credential: pair(42, "token-other"),
    });
    assert!(late.is_empty(), "{late:?}");
}

#[test]
fn a_newer_renewal_outdates_the_running_save() {
    let mut harness = Harness::with_mod_account();
    let first = harness.renew(42, "token-new");
    let ticket = job(&first).unwrap().ticket.clone();
    assert!(ticket.is_current());
    assert!(job(&harness.renew(42, "token-other")).is_none());
    assert!(!ticket.is_current());
    let second = harness.finish_save(&first, SaveOutcome::Superseded);
    let job = job(&second).unwrap();
    assert!(job.ticket.is_current() && job.credential.same_pair(&pair(42, "token-other")));
    assert!(has_notice(
        &harness.finish_save(&second, SaveOutcome::Saved),
        Code::Renewed
    ));
}

#[test]
fn an_unsaved_renewal_survives_unchanged_disk_data() {
    let mut harness = Harness::with_mod_account();
    let save = harness.renew(42, "token-new");
    let baseline = Some(pair(42, "token-old"));
    harness.finish_save(&save, SaveOutcome::Failed { baseline });
    assert!(harness.account.projection(true).refresh_unsaved);

    let needed = harness.send(Event::CredentialNeeded);
    assert_eq!(offered(&needed), None);
    let read = harness.finish_read(&needed, None, Some(vec![entry(42, "token-old")]));
    assert_eq!(offered(&read), Some(Some("token-new")));

    let retry = harness.op(AccountOp::RetrySave);
    assert!(matches!(
        &job(&retry).unwrap().place,
        SavePlace::Mod { retry: true, known: Some(known), .. } if known.same_pair(&pair(42, "token-old"))
    ));
    let failed = harness.finish_save(&retry, SaveOutcome::Failed { baseline: None });
    assert_eq!(answer(&failed), Some(Err(Code::Storage)));

    let needed = harness.send(Event::CredentialNeeded);
    let read = harness.finish_read(&needed, None, Some(vec![entry(42, "token-other")]));
    assert_eq!(offered(&read), Some(Some("token-other")));
    assert!(!harness.account.projection(true).refresh_unsaved);
}

#[test]
fn a_changed_file_wins_over_the_renewal() {
    let mut harness = Harness::with_mod_account();
    let save = harness.renew(42, "token-new");
    let effects = harness.finish_save(&save, SaveOutcome::Changed(pair(42, "token-other")));
    assert_eq!(offered(&effects), Some(Some("token-other")));
    assert!(!has_notice(&effects, Code::Renewed));
}

#[test]
fn only_a_changed_token_ends_a_rejection() {
    let mut harness = Harness::with_mod_account();
    let rejected = harness.send(Event::Rejected {
        generation: harness.account.generation(),
        credential: pair(42, "token-old"),
        code: AuthErrorCode::Expired,
    });
    assert_eq!(offered(&rejected), Some(None));
    assert_eq!(harness.status(), AccountStatus::Expired);

    for (token, offer) in [("token-old", None), ("token-new", Some(Some("token-new")))] {
        harness.now.mono = harness.account.next_deadline().unwrap();
        let poll = harness.send(Event::Tick);
        let read = harness.finish_read(&poll, None, Some(vec![entry(42, token)]));
        assert_eq!(offered(&read), offer);
    }
    assert_eq!(harness.status(), AccountStatus::Ready);
    assert_eq!(harness.account.next_deadline(), None);
}

#[test]
fn retry_offers_a_rejected_token_again() {
    let mut harness = Harness::with_mod_account();
    harness.send(Event::Rejected {
        generation: harness.account.generation(),
        credential: pair(42, "token-old"),
        code: AuthErrorCode::Invalid,
    });
    let retry = harness.op(AccountOp::Retry);
    assert_eq!(offered(&retry), Some(Some("token-old")));
}

#[test]
fn an_unknown_account_keeps_its_own_status() {
    let mut harness = Harness::with_mod_account();
    harness.send(Event::Rejected {
        generation: harness.account.generation(),
        credential: pair(42, "token-old"),
        code: AuthErrorCode::Unregistered,
    });
    assert_eq!(harness.status(), AccountStatus::Unregistered);
}

#[test]
fn an_attempt_keeps_the_token_of_an_unreadable_file_but_not_of_a_removed_account() {
    let mut harness = Harness::with_mod_account();
    let resumed = harness.send(Event::Resumed);
    let read = harness.finish_read(&resumed, None, Some(vec![]));
    assert_eq!(offered(&read), None);

    let needed = harness.send(Event::CredentialNeeded);
    let read = harness.finish_read(&needed, None, None);
    assert_eq!(offered(&read), Some(Some("token-old")));

    let needed = harness.send(Event::CredentialNeeded);
    let read = harness.finish_read(&needed, None, Some(vec![]));
    assert_eq!(offered(&read), Some(None));
    assert_eq!(harness.status(), AccountStatus::None);
}

#[test]
fn a_selected_mod_account_without_a_file_is_unreadable() {
    let setup = Setup {
        active_account: Some(account(Source::Mod, 42)),
        ..Setup::default()
    };
    let mut harness = Harness::started(&setup, None, vec![]);
    let retry = harness.op(AccountOp::Retry);
    harness.finish_read(&retry, None, None);
    assert_eq!(harness.status(), AccountStatus::Unreadable);
}

#[test]
fn sign_in_switches_on_its_own_connection() {
    let mut harness = Harness::with_mod_account();
    let attempt = harness.exchange();
    let effects = harness.send(Event::SignedIn {
        attempt,
        credential: pair(7, "token-other"),
    });
    assert_eq!(switched(&effects), Some(true));
    assert_eq!(offered(&effects), Some(Some("token-other")));
    assert!(matches!(job(&effects).unwrap().place, SavePlace::Service));

    let failed = harness.finish_save(&effects, SaveOutcome::Failed { baseline: None });
    assert!(!has_notice(&failed, Code::Renewed));
    let projection = harness.account.projection(true);
    assert_eq!(projection.selected, Some(account(Source::Service, 7)));
    assert!(projection.refresh_unsaved);
}

#[test]
fn the_exchange_waits_for_a_running_save() {
    let mut harness = Harness::with_mod_account();
    let attempt = attempt_of(&harness.op(AccountOp::SignIn));
    let save = harness.renew(42, "token-new");
    let returned = harness.send(Event::BrowserReturned {
        attempt,
        grant: Some(grant()),
    });
    assert!(returned.is_empty());
    let saved = harness.finish_save(&save, SaveOutcome::Saved);
    assert!(matches!(saved.last(), Some(Effect::Exchange { .. })));
}

#[test]
fn a_renewal_during_the_exchange_is_saved_first() {
    let mut harness = Harness::with_mod_account();
    let attempt = harness.exchange();
    let save = harness.renew(42, "token-new");
    assert!(matches!(job(&save).unwrap().place, SavePlace::Mod { .. }));
    harness.send(Event::ExchangeFailed { attempt });
    harness.finish_save(&save, SaveOutcome::Saved);
    let held = harness.account.usable().unwrap();
    assert!(held.same_pair(&pair(42, "token-new")));

    let attempt = harness.exchange();
    let save = harness.renew(42, "token-newer");
    let waiting = harness.send(Event::SignedIn {
        attempt,
        credential: pair(7, "token-other"),
    });
    assert!(waiting.is_empty(), "{waiting:?}");
    assert!(
        harness
            .send(Event::CredentialNeeded)
            .iter()
            .all(|effect| !matches!(effect, Effect::Credential { .. }))
    );
    assert!(harness.renew(7, "token-last").is_empty());
    assert!(harness.send(Event::Quit).is_empty());
    let saved = harness.finish_save(&save, SaveOutcome::Saved);
    assert_eq!(switched(&saved), Some(true));
    let last = job(&saved).unwrap();
    assert!(matches!(last.place, SavePlace::Service));
    assert!(last.credential.same_pair(&pair(7, "token-last")));
    let quiet = harness.finish_save(&saved, SaveOutcome::Saved);
    assert!(matches!(quiet.last(), Some(Effect::Quiesced)));
}

#[test]
fn a_sign_in_waits_for_the_running_save() {
    let mut harness = Harness::with_mod_account();
    let attempt = harness.exchange();
    let save = harness.renew(42, "token-new");
    let credential = pair(7, "token-other");
    harness.send(Event::SignedIn {
        attempt,
        credential,
    });
    let saved = harness.finish_save(&save, SaveOutcome::Saved);
    assert_eq!(switched(&saved), Some(true));
    assert_eq!(offered(&saved), Some(Some("token-other")));
}

#[test]
fn a_failed_or_cancelled_sign_in_keeps_the_account() {
    let mut harness = Harness::with_mod_account();
    let generation = harness.account.generation();

    let attempt = harness.exchange();
    assert_eq!(harness.status(), AccountStatus::SigningIn);
    let failed = harness.send(Event::ExchangeFailed { attempt });
    assert!(has_notice(&failed, Code::SignInFailed));
    assert_eq!(harness.status(), AccountStatus::Ready);
    assert!(harness.account.projection(true).sign_in_failed);

    let attempt = harness.exchange();
    assert!(!harness.account.projection(true).sign_in_failed);
    let cancelled = harness.op(AccountOp::CancelSignIn);
    assert!(matches!(cancelled[0], Effect::StopSignIn));
    assert!(!has_notice(&cancelled, Code::SignInFailed));
    let late = harness.send(Event::SignedIn {
        attempt,
        credential: pair(7, "token-other"),
    });
    assert!(late.is_empty());

    harness.op(AccountOp::SignIn);
    let second = harness.op(AccountOp::SignIn);
    assert!(matches!(second[0], Effect::StopSignIn));
    assert_eq!(answer(&second), Some(Err(Code::Cancelled)));
    let timeout = harness.send(Event::BrowserReturned {
        attempt: attempt_of(&second),
        grant: None,
    });
    assert!(has_notice(&timeout, Code::SignInFailed));

    assert_eq!(harness.account.generation(), generation);
    assert_eq!(harness.status(), AccountStatus::Ready);
}

#[test]
fn sign_out_deletes_only_the_service_credential() {
    let mut harness = Harness::started(&Setup::default(), Some(pair(7, "token-old")), vec![]);
    let effects = harness.op(AccountOp::SignOut);
    let tag = tag_of(&effects, |effect| match effect {
        Effect::DeleteService { tag } => Some(*tag),
        _ => None,
    });
    assert_eq!(switched(&effects), Some(false));
    assert_eq!(offered(&effects), Some(None));
    assert!(matches!(
        effects[0],
        Effect::SaveSetup {
            signed_out: true,
            ..
        }
    ));
    let deleted = harness.send(Event::ServiceDeleted {
        tag,
        deleted: false,
    });
    assert!(has_notice(&deleted, Code::Storage));
    assert_eq!(answer(&deleted), Some(Ok(())));
    let projection = harness.account.projection(true);
    assert_eq!(projection.status, AccountStatus::SignedOut);
    assert!(harness.account.disk.service.is_none());
}

#[test]
fn a_read_that_ends_after_sign_out_brings_nothing_back() {
    let setup = Setup {
        active_account: Some(account(Source::Service, 7)),
        ..Setup::default()
    };
    let mut harness = Harness::new(&setup);
    let read = harness.send(Event::Started);
    let effects = harness.op(AccountOp::SignOut);
    let tag = tag_of(&effects, |effect| match effect {
        Effect::DeleteService { tag } => Some(*tag),
        _ => None,
    });
    harness.finish_read(&read, Some(pair(7, "token-old")), None);
    harness.send(Event::ServiceDeleted { tag, deleted: true });
    assert!(harness.account.disk.service.is_none());
}

#[test]
fn quit_waits_for_the_save_once() {
    let is_quiet = |effects: &[Effect]| matches!(effects.last(), Some(Effect::Quiesced));
    let mut harness = Harness::with_mod_account();
    let save = harness.renew(42, "token-new");
    assert!(!is_quiet(&harness.send(Event::Quit)));
    assert!(is_quiet(&harness.finish_save(&save, SaveOutcome::Saved)));
    let late = harness.op(AccountOp::SignIn);
    assert_eq!(answer(&late), Some(Err(Code::Closing)));
    assert!(!is_quiet(&late));

    let mut harness = Harness::with_mod_account();
    let save = harness.renew(42, "token-new");
    harness.finish_save(&save, SaveOutcome::Failed { baseline: None });
    let retry = harness.send(Event::Quit);
    assert!(!is_quiet(&retry));
    assert!(is_quiet(&harness.finish_save(&retry, SaveOutcome::Saved)));
}

#[test]
fn the_folder_of_the_running_game_is_remembered() {
    let (steam, store) = ("/library/steamapps/common/Fallout76", "/games/Fallout76");
    let mut setup = Setup::default();
    for running in [true, false] {
        let mut harness = Harness::new(&setup);
        let started = harness.send(Event::Started);
        let (tag, last) = started
            .iter()
            .find_map(|effect| match effect {
                Effect::Discover { tag, last, .. } => Some((*tag, last.clone())),
                _ => None,
            })
            .unwrap();
        assert_eq!(last, setup.last_game_directory);
        let other = Installation {
            running,
            ..game(store)
        };
        let installations = vec![game(steam), other];
        harness.send(Event::Discovered { tag, installations });
        assert_eq!(harness.account.root, Some(store.into()));
        setup.last_game_directory = harness.account.last.clone();
    }
}

#[test]
fn another_game_folder_needs_a_choice_and_ends_the_mod_session() {
    let mut harness = Harness::with_mod_account();
    let first = "/library/steamapps/common/Fallout76";
    let second = "/other/library/steamapps/common/Fallout76";
    let discovery = harness.op(AccountOp::Discover);
    let tag = tag_of(&discovery, |effect| match effect {
        Effect::Discover { tag, .. } => Some(*tag),
        _ => None,
    });
    let found = harness.send(Event::Discovered {
        tag,
        installations: vec![game(first), game(second)],
    });
    assert_eq!(switched(&found), None);
    harness.finish_read(&found, None, Some(vec![entry(42, "token-old")]));
    let projection = harness.account.projection(true);
    assert_eq!(
        projection.roots,
        ["Fallout76 (library)", "Fallout76 (library) #2"]
    );
    assert_eq!(projection.selected_root.as_ref(), projection.roots.first());

    let chosen = harness.op(AccountOp::ChooseRoot { index: 1 });
    assert_eq!(switched(&chosen), Some(false));
    assert_eq!(offered(&chosen), Some(None));
    let read = harness.finish_read(&chosen, None, Some(vec![entry(42, "token-new")]));
    assert_eq!(offered(&read), Some(Some("token-new")));
    let projection = harness.account.projection(true);
    assert_eq!(projection.selected_root.as_ref(), projection.roots.last());
    assert_eq!(projection.expiry_ms, Some(Millis(100)));
}

#[test]
fn the_page_address_follows_pkce() {
    // Verifier and challenge of RFC 7636, appendix B.
    let verifier = [
        116, 24, 223, 180, 151, 153, 224, 37, 79, 250, 96, 125, 216, 173, 187, 186, 22, 212, 37,
        77, 105, 214, 191, 240, 91, 88, 5, 88, 83, 132, 141, 121,
    ];
    let secrets = sign_in::Secrets::from_random([0; 32], verifier);
    let state = "A".repeat(43);
    assert_eq!(secrets.state(), state);
    assert_eq!(
        secrets.url(PAGE, 5000),
        format!(
            "{PAGE}?redirect_uri=http%3A%2F%2F127.0.0.1%3A5000%2Fcallback&state={state}\
             &code_challenge=E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM&code_challenge_method=S256"
        )
    );
    assert_eq!(
        secrets
            .into_grant("code-1".into())
            .code_verifier
            .expose_secret(),
        "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk"
    );
}

#[test]
fn a_running_game_replaces_the_folder_of_a_rejected_account() {
    let (old, new) = ("/library/steamapps/common/Fallout76", "/games/Fallout76");
    let running = Installation {
        running: true,
        ..game(new)
    };
    let mut harness = Harness::with_mod_account();
    let search = |effects: &[Effect]| {
        tag_of(effects, |effect| match effect {
            Effect::Discover { tag, .. } => Some(*tag),
            _ => None,
        })
    };
    let before = search(&harness.op(AccountOp::Discover));
    let tag = search(&harness.send(Event::GameChanged { running: true }));
    assert_ne!(before, tag);
    let both = || vec![game(old), running.clone()];
    for (tag, installations) in [(before, vec![]), (tag, both())] {
        harness.send(Event::Discovered { tag, installations });
    }
    assert_eq!(harness.account.root, Some(old.into()));

    let rejected = harness.send(Event::Rejected {
        generation: harness.account.generation(),
        credential: pair(42, "token-old"),
        code: AuthErrorCode::Expired,
    });
    harness.send(Event::Discovered {
        tag: search(&rejected),
        installations: both(),
    });
    assert_eq!(harness.account.root, Some(new.into()));
}

#[test]
fn discovery_keeps_the_folder_while_a_renewal_is_saving() {
    let (old, new) = ("/library/steamapps/common/Fallout76", "/games/Fallout76");
    let running = Installation {
        running: true,
        ..game(new)
    };
    let mut harness = Harness::with_mod_account();
    let save = harness.renew(42, "token-new");
    let rejected = harness.send(Event::Rejected {
        generation: harness.account.generation(),
        credential: pair(42, "token-new"),
        code: AuthErrorCode::Expired,
    });
    let tag = tag_of(&rejected, |effect| match effect {
        Effect::Discover { tag, .. } => Some(*tag),
        _ => None,
    });
    let found = harness.send(Event::Discovered {
        tag,
        installations: vec![game(old), running],
    });
    assert_eq!(switched(&found), None);
    assert_eq!(harness.account.root, Some(old.into()));
    assert!(harness.account.disk.is_saving());
    harness.finish_save(&save, SaveOutcome::Saved);
    assert_eq!(harness.account.root, Some(old.into()));
}
