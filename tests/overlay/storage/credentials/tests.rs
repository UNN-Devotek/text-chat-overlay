use std::{fs, path::PathBuf, sync::Arc};

use secrecy::ExposeSecret;
use serde_json::{Value, json};

use super::{token_file::Renewal, *};
use crate::{
    account::{Credential, Ticket},
    config::TOKEN_FILE,
    ids::PlayerId,
    storage::files::testing::TestDir,
};

fn pair(id: u128, token: &str, expires_ms: i64) -> Credential {
    Credential {
        id: PlayerId(id),
        name: None,
        token: token.into(),
        expires_ms,
    }
}

fn ticket() -> Ticket {
    Ticket::issue(&Arc::default())
}

struct Game {
    dir: TestDir,
    file: PathBuf,
}

impl Game {
    fn new(document: &Value) -> Self {
        let dir = TestDir::new();
        let relative = format!("Data/modsdata/{TOKEN_FILE}");
        let file = dir.write(&relative, &document.to_string());
        Self { dir, file }
    }

    fn document(&self) -> Value {
        serde_json::from_slice(&fs::read(&self.file).unwrap()).unwrap()
    }

    fn save(
        &self,
        renewed: &Credential,
        known: &Credential,
        retry: bool,
        ticket: &Ticket,
        pause: impl FnMut(Duration),
    ) -> SaveOutcome {
        self.save_staged(renewed, known, retry, ticket, pause, Staged::write)
    }

    fn save_staged(
        &self,
        renewed: &Credential,
        known: &Credential,
        retry: bool,
        ticket: &Ticket,
        mut pause: impl FnMut(Duration),
        mut stage: impl FnMut(&Path, &[u8]) -> Result<Staged, FileError>,
    ) -> SaveOutcome {
        let renewal = Renewal {
            root: &self.dir.0,
            credential: renewed,
            known: Some(known),
            retry,
            game_running: true,
        };
        token_file::save(&renewal, ticket, &mut pause, &mut stage)
    }
}

fn two_accounts() -> Value {
    json!({
        "version": 3,
        "tokens": {
            "42": {"token": "old", "expiresAt": 100.0, "name": "kept"},
            "7": {"token": "other", "expiresAt": 5}
        }
    })
}

#[test]
fn a_renewal_changes_only_two_fields() {
    let game = Game::new(&two_accounts());
    let outcome = game.save(
        &pair(42, "new", 200),
        &pair(42, "old", 100),
        false,
        &ticket(),
        |_| {},
    );
    assert!(matches!(outcome, SaveOutcome::Saved));
    let mut expected = two_accounts();
    expected["tokens"]["42"]["token"] = "new".into();
    expected["tokens"]["42"]["expiresAt"] = 200.into();
    assert_eq!(game.document(), expected);
}

#[test]
fn a_renewal_keeps_the_warning_line_of_the_mod() {
    const WARNING: &str = "// WARNING! Do NOT share this file!\n";
    let game = Game::new(&two_accounts());
    let json = fs::read_to_string(&game.file).unwrap();
    fs::write(&game.file, format!("{WARNING}{json}")).unwrap();
    let outcome = game.save(
        &pair(42, "new", 200),
        &pair(42, "old", 100),
        false,
        &ticket(),
        |_| {},
    );
    assert!(matches!(outcome, SaveOutcome::Saved));
    let saved = fs::read_to_string(&game.file).unwrap();
    let document: Value = serde_json::from_str(saved.strip_prefix(WARNING).unwrap()).unwrap();
    assert_eq!(document["tokens"]["42"]["token"], "new");
    let accounts = token_file::read(&game.dir.0, &mut |_| {}).unwrap();
    let names = accounts
        .iter()
        .map(|account| account.credential.as_ref()?.name.as_deref());
    assert!(names.eq([None, Some("kept")]));
}

#[test]
fn reads_pending_registrations_without_tokens_and_preserves_them_on_renewal() {
    let mut document = two_accounts();
    document["registration"] = serde_json::json!({
        "6": {"code": "sample-code", "expiresAt": 1900000000},
        "08": {"code": "bad-key", "expiresAt": 1900000000},
        "9": {"code": "bad-time", "expiresAt": 1.5}
    });
    let game = Game::new(&document);
    let accounts = token_file::read(&game.dir.0, &mut |_| {}).unwrap();
    assert_eq!(accounts.len(), 3);
    let pending = &accounts[0];
    assert_eq!(pending.id, PlayerId(6));
    assert!(pending.credential.is_none());
    assert_eq!(
        pending.registration.as_ref().unwrap().expires_ms,
        1_900_000_000_000
    );
    assert!(!format!("{pending:?}").contains("sample-code"));

    let outcome = game.save(
        &pair(42, "new", 200),
        &pair(42, "old", 100),
        false,
        &ticket(),
        |_| {},
    );
    assert!(matches!(outcome, SaveOutcome::Saved));
    assert_eq!(game.document()["registration"], document["registration"]);
}

#[test]
fn the_mod_wins_if_it_writes_after_the_baseline() {
    let game = Game::new(&two_accounts());
    let mut by_mod = two_accounts();
    by_mod["tokens"]["42"]["token"] = "mod".into();
    let outcome = game.save(
        &pair(42, "new", 200),
        &pair(42, "old", 100),
        false,
        &ticket(),
        |_| fs::write(&game.file, by_mod.to_string()).unwrap(),
    );
    let SaveOutcome::Changed(stored) = outcome else {
        panic!("{outcome:?}");
    };
    assert_eq!(stored.token.expose_secret(), "mod");
    assert_eq!(game.document(), by_mod);
}

#[test]
fn a_write_after_staging_restarts_the_merge() {
    let renewed = pair(42, "new", 200);
    let known = pair(42, "old", 100);
    let save = |game: &Game, writes: &[Value]| {
        let mut writes = writes.iter();
        let mut stages = 0;
        let outcome = game.save_staged(
            &renewed,
            &known,
            false,
            &ticket(),
            |_| {},
            |path, bytes| {
                stages += 1;
                let staged = Staged::write(path, bytes);
                if let Some(document) = writes.next() {
                    fs::write(path, document.to_string()).unwrap();
                }
                staged
            },
        );
        (outcome, stages)
    };
    let with = |id: &str, token: &str| {
        let mut document = two_accounts();
        document["tokens"][id]["token"] = token.into();
        document
    };

    let game = Game::new(&two_accounts());
    let (outcome, stages) = save(&game, &[with("7", "other 2")]);
    assert!(matches!(outcome, SaveOutcome::Saved));
    assert_eq!(stages, 2);
    assert_eq!(game.document()["tokens"]["7"]["token"], "other 2");
    assert_eq!(game.document()["tokens"]["42"]["token"], "new");

    let game = Game::new(&two_accounts());
    let (outcome, _) = save(&game, &[with("42", "mod")]);
    assert!(matches!(outcome, SaveOutcome::Changed(_)));
    assert_eq!(game.document(), with("42", "mod"));

    let game = Game::new(&two_accounts());
    let writes = ["a", "b", "c", "d"].map(|token| with("7", token));
    let (outcome, stages) = save(&game, &writes);
    assert!(matches!(outcome, SaveOutcome::Failed { .. }));
    assert_eq!(stages, 3);
    assert_eq!(game.document(), writes[2]);
}

#[test]
fn a_retry_keeps_the_first_baseline() {
    let game = Game::new(&two_accounts());
    let renewed = pair(42, "new", 200);
    let stale = game.save(&renewed, &pair(42, "older", 1), true, &ticket(), |_| {});
    assert!(matches!(stale, SaveOutcome::Changed(_)));
    let same = game.save(&renewed, &pair(42, "old", 100), true, &ticket(), |_| {});
    assert!(matches!(same, SaveOutcome::Saved));
}

#[cfg(unix)]
#[test]
fn a_renewal_rechecks_where_the_token_link_points() {
    use std::os::unix::fs::symlink;

    let game = Game::new(&two_accounts());
    let old = game.dir.0.join("old.json");
    let new = game.dir.write("new.json", &two_accounts().to_string());
    fs::rename(&game.file, &old).unwrap();
    symlink(&old, &game.file).unwrap();
    let mut redirected = false;
    let outcome = game.save_staged(
        &pair(42, "new", 200),
        &pair(42, "old", 100),
        false,
        &ticket(),
        |_| {},
        |path, bytes| {
            let staged = Staged::write(path, bytes)?;
            if !redirected {
                fs::remove_file(&game.file).unwrap();
                symlink(&new, &game.file).unwrap();
                redirected = true;
            }
            Ok(staged)
        },
    );
    assert!(matches!(outcome, SaveOutcome::Saved));
    assert_eq!(game.document()["tokens"]["42"]["token"], "new");
    assert_eq!(fs::read_to_string(old).unwrap(), two_accounts().to_string());
}

#[test]
fn an_outdated_or_impossible_save_writes_nothing() {
    let game = Game::new(&two_accounts());
    let latest = Arc::default();
    let outdated = Ticket::issue(&latest);
    Ticket::issue(&latest);
    let known = pair(42, "old", 100);
    let outcome = game.save(&pair(42, "new", 200), &known, false, &outdated, |_| {});
    assert!(matches!(outcome, SaveOutcome::Superseded));
    let missing = game.save(&pair(9, "new", 200), &known, false, &ticket(), |_| {});
    assert!(matches!(missing, SaveOutcome::Failed { .. }));
    let large = pair(42, &"x".repeat(MAX_BYTES), 200);
    let too_large = game.save(&large, &known, false, &ticket(), |_| {});
    assert!(matches!(too_large, SaveOutcome::Failed { .. }));
    assert_eq!(game.document(), two_accounts());
    assert_eq!(
        fs::read_dir(game.file.parent().unwrap()).unwrap().count(),
        1
    );
}

#[test]
fn a_partial_file_is_read_again() {
    let game = Game::new(&two_accounts());
    let whole = fs::read(&game.file).unwrap();
    fs::write(&game.file, &whole[..20]).unwrap();
    let mut delays = Vec::new();
    let accounts = token_file::read(&game.dir.0, &mut |delay| {
        delays.push(delay.as_millis());
        if delays.len() == 2 {
            fs::write(&game.file, &whole).unwrap();
        }
    });
    assert_eq!(accounts.unwrap().len(), 2);
    assert_eq!(delays, [100, 300]);

    fs::write(&game.file, "{").unwrap();
    assert!(token_file::read(&game.dir.0, &mut |_| {}).is_err());
    assert_eq!(fs::read(&game.file).unwrap(), b"{");
}

#[test]
fn malformed_accounts_stay_visible_without_hiding_others() {
    let entry = |token: Value, expires: Value| json!({"token": token, "expiresAt": expires});
    let game = Game::new(&json!({"tokens": {
        "10": entry(" a ".into(), 123.0.into()),
        "9": entry("".into(), 1.into()),
        "8": entry("a".into(), "1".into()),
        "7": entry("a".into(), json!(-0.5)),
        "6": entry("a".into(), 0.into()),
        "-6": entry("a".into(), 0.into()),
        "05": entry("a".into(), 1.into()),
        "42949672954294967295": entry("a".into(), 1.into()),
        "5": null
    }}));
    let accounts = token_file::read(&game.dir.0, &mut |_| {}).unwrap();
    let seen: Vec<_> = accounts
        .iter()
        .map(|account| {
            let pair = account.credential.as_ref();
            let pair = pair.map(|pair| (pair.token.expose_secret(), pair.expires_ms));
            (account.id.0, pair)
        })
        .collect();
    assert_eq!(
        seen,
        [
            (5, None),
            (6, Some(("a", 0))),
            (7, None),
            (8, None),
            (9, None),
            (10, Some((" a ", 123))),
            (42_949_672_954_294_967_295, Some(("a", 1)))
        ]
    );

    for (document, count) in [
        (json!({}), Some(0)),
        (json!({"tokens": {}}), Some(0)),
        (json!({"tokens": []}), None),
        (json!([]), None),
    ] {
        let game = Game::new(&document);
        let accounts = token_file::read(&game.dir.0, &mut |_| {}).ok();
        assert_eq!(accounts.map(|list| list.len()), count, "{document}");
    }
}

#[test]
fn the_service_credential_survives_a_restart() {
    let dir = TestDir::new();
    let path = dir.0.join("profile/credential.dat");
    assert!(read(Some(&path), None).service.is_none());
    let job = SaveJob {
        credential: pair(42_949_672_954_294_967_295, "secret\"", 5),
        place: SavePlace::Service,
        ticket: ticket(),
    };
    assert!(matches!(save(&path, &job), SaveOutcome::Saved));
    let stored = read(Some(&path), None).service.unwrap();
    assert!(stored.id == job.credential.id && stored.same_pair(&job.credential));
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = fs::metadata(&path).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
    }
    #[cfg(windows)]
    assert!(!String::from_utf8_lossy(&fs::read(&path).unwrap()).contains("secret"));

    fs::write(&path, "damaged").unwrap();
    assert!(read(Some(&path), None).service.is_none());
    assert!(path.exists());
    assert!(delete_service(&path) && delete_service(&path));
}

#[cfg(unix)]
#[test]
fn a_service_credential_link_cannot_read_or_replace_another_profile() {
    use std::os::unix::fs::symlink;

    let dir = TestDir::new();
    let other = dir.0.join("other/credential.dat");
    let profile = dir.0.join("profile/credential.dat");
    let mut job = SaveJob {
        credential: pair(42, "first", 5),
        place: SavePlace::Service,
        ticket: ticket(),
    };
    assert!(matches!(save(&other, &job), SaveOutcome::Saved));
    fs::create_dir_all(profile.parent().unwrap()).unwrap();
    symlink(&other, &profile).unwrap();
    assert!(read(Some(&profile), None).service.is_none());
    job.credential = pair(42, "second", 10);
    assert!(matches!(save(&profile, &job), SaveOutcome::Failed { .. }));
    let stored = read(Some(&other), None).service.unwrap();
    assert_eq!(stored.expires_ms, 5);
}
