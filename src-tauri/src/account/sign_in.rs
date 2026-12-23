//! Browser sign-in. `state`, the verifier, the code and the page address never reach a log.

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use secrecy::{ExposeSecret, SecretString};
use sha2::{Digest, Sha256};

use super::{Account, Credential, Effect, SignIn, Stage, Wait};
use crate::{
    ids::Id,
    ipc::types::Code,
    settings::model::{AccountRef, Source},
};

/// Both fields of the `signIn` message.
#[derive(Debug)]
pub struct Grant {
    pub code: SecretString,
    pub code_verifier: SecretString,
}

pub struct Secrets {
    state: SecretString,
    verifier: SecretString,
}

impl Secrets {
    pub fn from_random(state: [u8; 32], verifier: [u8; 32]) -> Self {
        Self {
            state: URL_SAFE_NO_PAD.encode(state).into(),
            verifier: URL_SAFE_NO_PAD.encode(verifier).into(),
        }
    }

    pub fn state(&self) -> &str {
        self.state.expose_secret()
    }

    /// `page` has no query.
    pub fn url(&self, page: &str, port: u16) -> String {
        let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(self.verifier.expose_secret()));
        let state = self.state();
        format!(
            "{page}?redirect_uri=http%3A%2F%2F127.0.0.1%3A{port}%2Fcallback&state={state}\
             &code_challenge={challenge}&code_challenge_method=S256"
        )
    }

    pub fn into_grant(self, code: SecretString) -> Grant {
        Grant {
            code,
            code_verifier: self.verifier,
        }
    }
}

impl Account {
    pub(super) fn start_sign_in(&mut self, out: &mut Vec<Effect>) -> Result<Wait, Code> {
        let page = self.sign_in_page.ok_or(Code::Unavailable)?;
        self.cancel_sign_in(out);
        self.sign_in_failed = false;
        let attempt = self.tag();
        self.sign_in = Some(SignIn {
            attempt,
            stage: Stage::Browser,
        });
        out.push(Effect::StartSignIn { attempt, page });
        Ok(Wait::Browser)
    }

    pub(super) fn cancel_sign_in(&mut self, out: &mut Vec<Effect>) {
        if let Some(SignIn { attempt, .. }) = self.sign_in.take() {
            out.push(Effect::StopSignIn { attempt });
            self.reply_waiting(Wait::Browser, Err(Code::Cancelled), out);
        }
    }

    pub(super) fn fail_sign_in(&mut self, out: &mut Vec<Effect>) {
        self.sign_in = None;
        self.sign_in_failed = true;
        out.push(Effect::Notice(Code::SignInFailed));
    }

    /// Call only without an unfinished save, because it belongs to the previous account.
    pub(super) fn continue_sign_in(&mut self, out: &mut Vec<Effect>) {
        let Some(SignIn { attempt, stage }) = self.sign_in.take() else {
            return;
        };
        let stage = match stage {
            Stage::Accepted(credential) => return self.signed_in(credential, out),
            Stage::Returned(grant) => {
                out.push(Effect::Exchange { attempt, grant });
                Stage::Exchanging
            }
            unchanged => unchanged,
        };
        self.sign_in = Some(SignIn { attempt, stage });
    }

    fn signed_in(&mut self, credential: Credential, out: &mut Vec<Effect>) {
        self.signed_out = false;
        let account = AccountRef {
            source: Source::Service,
            id: credential.id,
        };
        if self.selected != Some(account) {
            self.switch(Some(account), true, out);
        }
        self.rejection = None;
        // The session waits for the credential even if it is the same one.
        self.offered = None;
        self.hold(credential);
        self.disk.delete_due = false;
        self.disk.save_credential();
        self.save_setup(out);
    }

    pub(super) fn is_attempt(&self, attempt: Id) -> bool {
        self.sign_in
            .as_ref()
            .is_some_and(|sign_in| sign_in.attempt == attempt)
    }

    pub(super) fn accepted(&mut self) -> Option<&mut Credential> {
        match &mut self.sign_in.as_mut()?.stage {
            Stage::Accepted(credential) => Some(credential),
            _ => None,
        }
    }

    pub(super) fn is_exchanging(&self) -> bool {
        self.sign_in
            .as_ref()
            .is_some_and(|sign_in| matches!(sign_in.stage, Stage::Exchanging | Stage::Accepted(_)))
    }
}
