//! Marble's session only. The frontend receives sign-in status, never a stored credential.
use crate::auth::{ExpirySource, Identity};
use crate::error::{Error, Result};

pub trait Vault {
    fn load(&self) -> Result<Option<Vec<u8>>>;
    fn store(&self, bytes: &[u8]) -> Result<()>;
    fn remove(&self) -> Result<()>;
}

pub struct SystemVault;

#[cfg(target_os = "macos")]
struct Keychain<'a> {
    service: &'a str,
    // Whether to sign in again next time. The file is empty and says nothing about who.
    again: std::path::PathBuf,
}

#[cfg(target_os = "macos")]
mod mac {
    use super::*;
    use security_framework::os::macos::keychain::{KeychainUserInteractionLock, SecKeychain};
    use security_framework::passwords::{
        delete_generic_password, get_generic_password, set_generic_password,
    };
    use security_framework_sys::base::errSecItemNotFound;

    fn ssc() -> Keychain<'static> {
        let home = std::env::var_os("HOME").unwrap_or_default();
        Keychain {
            service: "local.ssc.app.session.v1",
            again: std::path::Path::new(&home)
                .join("Library/Application Support/local.ssc.app/signed-in"),
        }
    }
    const ACCOUNT: &str = "spotify";

    // macOS sees every new build of Marble as a different app, and would ask for the user's
    // password before showing it what an older build saved. While this is held it says no
    // instead, and Marble signs in again.
    fn quietly() -> Result<KeychainUserInteractionLock> {
        SecKeychain::disable_user_interaction()
            .map_err(|_| Error::Other("Keychain is unavailable.".into()))
    }

    impl Vault for SystemVault {
        fn load(&self) -> Result<Option<Vec<u8>>> {
            ssc().load()
        }
        fn store(&self, bytes: &[u8]) -> Result<()> {
            ssc().store(bytes)
        }
        fn remove(&self) -> Result<()> {
            ssc().remove()
        }
    }

    impl Vault for Keychain<'_> {
        fn load(&self) -> Result<Option<Vec<u8>>> {
            let _quiet = quietly()?;
            match get_generic_password(self.service, ACCOUNT) {
                Ok(bytes) if bytes != SIGN_IN_AGAIN => Ok(Some(bytes)),
                // Nothing saved, saved by another build, or the Keychain is locked.
                _ => Ok(self.again.exists().then(|| SIGN_IN_AGAIN.to_vec())),
            }
        }

        fn store(&self, bytes: &[u8]) -> Result<()> {
            if let Some(folder) = self.again.parent() {
                let _ = std::fs::create_dir_all(folder);
            }
            let noted = std::fs::write(&self.again, "");
            if bytes == SIGN_IN_AGAIN {
                self.forget();
                return noted
                    .map_err(|_| Error::Other("Couldn’t save the Spotify session.".into()));
            }
            let _quiet = quietly()?;
            // An updated entry still belongs to the build that made it, so make a new one.
            let _ = delete_generic_password(self.service, ACCOUNT);
            set_generic_password(self.service, ACCOUNT, bytes).map_err(|_| {
                Error::Other(
                    "Keychain is unavailable. Marble will stay signed in for this session only."
                        .into(),
                )
            })
        }

        fn remove(&self) -> Result<()> {
            let file = std::fs::remove_file(&self.again);
            let kept = file.is_err_and(|e| e.kind() != std::io::ErrorKind::NotFound);
            if !self.forget() || kept {
                return Err(Error::Other(
                    "Marble couldn’t remove its saved session. Try signing out again.".into(),
                ));
            }
            Ok(())
        }
    }

    impl Keychain<'_> {
        // Another build's entry can't be deleted without a password, but it can be blanked.
        fn forget(&self) -> bool {
            let Ok(_quiet) = quietly() else { return false };
            match delete_generic_password(self.service, ACCOUNT) {
                Ok(()) => true,
                Err(e) if e.code() == errSecItemNotFound => true,
                Err(_) => set_generic_password(self.service, ACCOUNT, SIGN_IN_AGAIN).is_ok(),
            }
        }
    }
}

#[cfg(not(target_os = "macos"))]
impl Vault for SystemVault {
    fn load(&self) -> Result<Option<Vec<u8>>> {
        Ok(None)
    }
    fn store(&self, _: &[u8]) -> Result<()> {
        Ok(())
    }
    fn remove(&self) -> Result<()> {
        Ok(())
    }
}

#[derive(Default)]
pub struct Session {
    pub current: Option<Identity>,
    checked: bool,
    confirmed: bool,
    expired: Option<ExpirySource>,
    // Set when a session ends by itself while Marble is open.
    ended: bool,
    reconnected_at: Option<u64>,
}

// Kept instead of a sign-in that has no deadline. It holds nothing about the account.
// The next launch asks Spotify to continue its own browser session.
const SIGN_IN_AGAIN: &[u8] = b"sign-in-again";
// Stops a sign-in that Spotify keeps rejecting from reopening its window over and over.
const RECONNECT_GAP_MS: u64 = 10 * 60 * 1000;

impl Session {
    // Read the Keychain once per process. An expired session can use the normal
    // Spotify sign-in flow once on launch, never in a polling loop.
    pub fn restore(&mut self, vault: &impl Vault) -> Result<bool> {
        if self.checked {
            return Ok(false);
        }
        self.checked = true;
        let Some(bytes) = vault.load()? else {
            return Ok(false);
        };
        if bytes == SIGN_IN_AGAIN {
            // Signing in replaces it, so it doesn't matter if this fails.
            let _ = vault.remove();
            return Ok(true);
        }
        let Ok(mut identity) = serde_json::from_slice::<Identity>(&bytes) else {
            vault.remove()?;
            return Ok(false);
        };
        if !identity.complete() || identity.expires_at_ms.is_none() {
            vault.remove()?;
            return Ok(false);
        }
        if !identity.usable() {
            self.expired = Some(identity.expiry_source);
            vault.remove()?;
            return Ok(true);
        }
        // Retire a still-valid local estimate once. Unlabelled legacy deadlines
        // might be real, so they keep their original cutoff.
        if identity.expiry_source == ExpirySource::Estimated {
            vault.store(SIGN_IN_AGAIN)?;
            identity.expires_at_ms = None;
            identity.expiry_source = ExpirySource::SessionOnly;
        }
        self.current = Some(identity);
        self.confirmed = true;
        Ok(false)
    }

    // A missing deadline cannot overwrite a known one for the same session.
    pub fn signed_in(&mut self, identity: Identity) -> bool {
        if !identity.usable() || identity.expiry_source == ExpirySource::Estimated {
            return false;
        }
        if identity.expires_at_ms.is_none()
            && self
                .current
                .as_ref()
                .is_some_and(|old| old.access_token == identity.access_token)
        {
            return false;
        }
        self.checked = true;
        self.current = Some(identity);
        self.expired = None;
        self.ended = false;
        self.confirmed = false;
        true
    }

    // This is independent of the once-per-launch Keychain read. Invalidate a
    // running session exactly once, including when the computer wakes from sleep.
    pub fn check_expiry(&mut self, vault: &impl Vault, now: u64) -> Result<Option<ExpirySource>> {
        if let Some(identity) = self.current.as_ref()
            && !identity.usable_at(now)
        {
            self.expired = Some(identity.expiry_source);
            self.ended = true;
            self.current = None;
            self.confirmed = false;
            vault.remove()?;
        }
        Ok(self.expired.take())
    }

    /// Whether to open Spotify's sign-in once for a session that ended by itself.
    /// Signing out never does, and nor does a second loss soon after the first.
    pub fn reconnect(&mut self, now: u64) -> bool {
        let recent = self
            .reconnected_at
            .is_some_and(|at| now.saturating_sub(at) < RECONNECT_GAP_MS);
        if !std::mem::take(&mut self.ended) || recent {
            return false;
        }
        self.reconnected_at = Some(now);
        true
    }

    // Save only after Spotify has returned the user's profile for this exact session.
    pub fn confirm(&mut self, vault: &impl Vault, identity: &Identity) -> Result<()> {
        if self.confirmed || !identity.usable() || self.current.as_ref() != Some(identity) {
            return Ok(());
        }
        if identity.expiry_source == ExpirySource::SessionOnly {
            // This also replaces any earlier account that was saved.
            vault.store(SIGN_IN_AGAIN)?;
        } else {
            let bytes = serde_json::to_vec(identity)
                .map_err(|_| Error::Other("Couldn’t save the Spotify session.".into()))?;
            vault.store(&bytes)?;
        }
        self.confirmed = true;
        Ok(())
    }

    pub fn sign_out(&mut self, vault: &impl Vault) -> Result<()> {
        vault.remove()?;
        self.checked = true;
        self.current = None;
        self.expired = None;
        self.ended = false;
        self.confirmed = false;
        Ok(())
    }

    // An old in-flight request must not sign a newer account out.
    pub fn rejected(&mut self, vault: &impl Vault, identity: &Identity) -> Result<bool> {
        if self.current.as_ref() != Some(identity) {
            return Ok(false);
        }
        self.current = None;
        self.expired = None;
        self.ended = true;
        self.confirmed = false;
        vault.remove()?;
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    #[derive(Default)]
    struct Memory(RefCell<Option<Vec<u8>>>);
    impl Vault for Memory {
        fn load(&self) -> Result<Option<Vec<u8>>> {
            Ok(self.0.borrow().clone())
        }
        fn store(&self, bytes: &[u8]) -> Result<()> {
            self.0.replace(Some(bytes.to_vec()));
            Ok(())
        }
        fn remove(&self) -> Result<()> {
            self.0.replace(None);
            Ok(())
        }
    }

    fn example() -> Identity {
        Identity {
            access_token: "test".into(),
            client_token: "client".into(),
            expires_at_ms: Some(crate::auth::now_ms() + 120_000),
            expiry_source: ExpirySource::Reported,
            anonymous: false,
        }
    }

    #[cfg(target_os = "macos")]
    #[test]
    #[ignore = "requires an unlocked user Keychain"]
    fn mac_keychain_round_trip_with_a_disposable_entry() {
        let service = format!("local.ssc.app.test.{}", uuid::Uuid::new_v4());
        let vault = disposable(&service);
        assert!(vault.load().unwrap().is_none());
        let identity = example();
        let mut state = Session::default();
        state.signed_in(identity.clone());
        state.confirm(&vault, &identity).unwrap();
        let mut reopened = Session::default();
        let restored = reopened.restore(&vault);
        let matches = reopened.current.as_ref() == Some(&identity);
        reopened.sign_out(&vault).unwrap();
        assert!(!restored.unwrap());
        assert!(matches);
        assert!(vault.load().unwrap().is_none());
    }

    #[cfg(target_os = "macos")]
    fn disposable(service: &str) -> Keychain<'_> {
        Keychain {
            service,
            again: std::env::temp_dir().join(service),
        }
    }

    // Another app's entry stands in for one saved by an older build of Marble.
    #[cfg(target_os = "macos")]
    #[test]
    #[ignore = "requires an unlocked user Keychain"]
    fn an_older_builds_entry_never_asks_for_a_password() {
        let service = format!("local.ssc.app.test.{}", uuid::Uuid::new_v4());
        let vault = disposable(&service);
        let security = |args: &[&str]| {
            std::process::Command::new("/usr/bin/security")
                .args(args)
                .args(["-a", "spotify", "-s", &service])
                .output()
                .unwrap()
        };
        let made = security(&[
            "add-generic-password",
            "-w",
            "old",
            "-T",
            "/usr/bin/security",
        ]);
        assert!(made.status.success());
        let started = std::time::Instant::now();
        let unknown = vault.load();
        let stored = vault.store(SIGN_IN_AGAIN);
        let next = Session::default().restore(&vault);
        let stored_again = vault.store(SIGN_IN_AGAIN);
        let signed_out = Session::default().sign_out(&vault);
        let after = vault.load();
        let took = started.elapsed().as_secs();
        security(&["delete-generic-password"]);
        // It can't be read, so it counts as signed out.
        assert_eq!(unknown.unwrap(), None);
        stored.unwrap();
        stored_again.unwrap();
        assert!(next.unwrap());
        signed_out.unwrap();
        // Signing out sticks.
        assert_eq!(after.unwrap(), None);
        assert!(took < 5);
    }

    #[test]
    fn restart_restores_confirmed_session_and_logout_prevents_restoration() {
        let vault = Memory::default();
        let mut first = Session::default();
        first.signed_in(example());
        assert!(vault.load().unwrap().is_none());
        let confirmed = first.current.clone().unwrap();
        first.confirm(&vault, &confirmed).unwrap();
        let mut second = Session::default();
        assert!(!second.restore(&vault).unwrap());
        assert!(second.current == first.current);
        let old = second.current.clone().unwrap();
        second.sign_out(&vault).unwrap();
        second.confirm(&vault, &old).unwrap();
        assert!(vault.load().unwrap().is_none());
        let mut third = Session::default();
        assert!(!third.restore(&vault).unwrap());
        assert!(third.current.is_none());
    }

    #[test]
    fn expired_session_reconnects_once_and_corrupt_or_incomplete_entries_do_not() {
        let vault = Memory::default();
        for (identity, reconnect) in [
            (
                Identity {
                    expires_at_ms: Some(0),
                    ..example()
                },
                true,
            ),
            (
                Identity {
                    anonymous: true,
                    ..example()
                },
                false,
            ),
            (
                Identity {
                    client_token: String::new(),
                    ..example()
                },
                false,
            ),
        ] {
            vault
                .store(&serde_json::to_vec(&identity).unwrap())
                .unwrap();
            let mut session = Session::default();
            assert_eq!(session.restore(&vault).unwrap(), reconnect);
            assert!(!session.restore(&vault).unwrap());
            assert!(session.current.is_none());
            assert!(vault.load().unwrap().is_none());
        }
        vault.store(b"bad record").unwrap();
        assert!(!Session::default().restore(&vault).unwrap());
        assert!(vault.load().unwrap().is_none());
    }

    fn undated() -> Identity {
        Identity {
            expires_at_ms: None,
            expiry_source: ExpirySource::SessionOnly,
            ..example()
        }
    }

    #[test]
    fn a_reported_deadline_takes_precedence_over_missing_metadata() {
        let vault = Memory::default();
        let mut session = Session::default();
        let reported = example();
        assert!(session.signed_in(undated()));
        assert!(session.signed_in(reported.clone()));
        session.confirm(&vault, &reported).unwrap();
        let original = vault.load().unwrap();
        assert!(original.is_some());
        assert!(!session.signed_in(undated()));
        session.confirm(&vault, &undated()).unwrap();
        assert!(session.current.as_ref() == Some(&reported));
        assert!(vault.load().unwrap() == original);

        // A different session must not inherit or restore the earlier account.
        let next = Identity {
            access_token: "other fixture".into(),
            ..undated()
        };
        assert!(session.signed_in(next.clone()));
        session.confirm(&vault, &next).unwrap();
        session.confirm(&vault, &reported).unwrap();
        assert!(session.current.as_ref() == Some(&next));
        assert_eq!(vault.load().unwrap().as_deref(), Some(SIGN_IN_AGAIN));
    }

    #[test]
    fn undated_session_has_no_local_timer_and_ends_on_401_or_sign_out() {
        let vault = Memory::default();
        let mut session = Session::default();
        let now = crate::auth::now_ms();
        let identity = undated();
        assert!(session.signed_in(identity.clone()));
        session.confirm(&vault, &identity).unwrap();
        for minutes in [29, 30, 31, 60, 24 * 60, 7 * 24 * 60] {
            assert_eq!(
                session
                    .check_expiry(&vault, now + minutes * 60_000)
                    .unwrap(),
                None
            );
            assert!(session.current.as_ref() == Some(&identity));
        }
        // The next launch signs in again, once, and nothing private was kept.
        assert_eq!(vault.load().unwrap().as_deref(), Some(SIGN_IN_AGAIN));
        let mut reopened = Session::default();
        assert!(reopened.restore(&vault).unwrap());
        assert!(!reopened.restore(&vault).unwrap());
        assert!(reopened.current.is_none());
        assert!(vault.load().unwrap().is_none());
        assert!(session.rejected(&vault, &identity).unwrap());
        assert!(!session.rejected(&vault, &identity).unwrap());
        assert!(session.current.is_none());
        assert!(session.signed_in(identity));
        session.sign_out(&vault).unwrap();
        assert!(session.current.is_none());
    }

    #[test]
    fn invalid_saved_sessions_cannot_become_undated_logins() {
        let vault = Memory::default();
        for source in ["reported", "estimated", "unknown", "sessionOnly"] {
            let mut entry = serde_json::to_value(example()).unwrap();
            entry["expirySource"] = source.into();
            entry["expiresAtMs"] = serde_json::Value::Null;
            vault.store(&serde_json::to_vec(&entry).unwrap()).unwrap();
            let mut session = Session::default();
            assert!(!session.restore(&vault).unwrap());
            assert!(session.current.is_none());
            assert!(vault.load().unwrap().is_none());
        }
    }

    #[test]
    fn a_live_old_estimate_is_retired_from_the_vault_during_upgrade() {
        let vault = Memory::default();
        let old = Identity {
            expiry_source: ExpirySource::Estimated,
            ..example()
        };
        vault.store(&serde_json::to_vec(&old).unwrap()).unwrap();
        let mut session = Session::default();
        assert!(!session.restore(&vault).unwrap());
        assert_eq!(
            session
                .check_expiry(&vault, old.expires_at_ms.unwrap())
                .unwrap(),
            None
        );
        assert!(session.current.as_ref() == Some(&undated()));
        session.confirm(&vault, &undated()).unwrap();
        assert_eq!(vault.load().unwrap().as_deref(), Some(SIGN_IN_AGAIN));
        let mut reopened = Session::default();
        assert!(reopened.restore(&vault).unwrap());
        assert!(reopened.current.is_none());
    }

    #[test]
    fn active_expiry_is_reported_once_per_session_without_reloading_the_vault() {
        let vault = Memory::default();
        let mut session = Session::default();
        for source in [ExpirySource::Reported, ExpirySource::Unknown] {
            let identity = Identity {
                expiry_source: source,
                ..example()
            };
            let cutoff = identity.expires_at_ms.unwrap();
            assert!(session.signed_in(identity.clone()));
            session.confirm(&vault, &identity).unwrap();
            assert_eq!(session.check_expiry(&vault, cutoff - 1).unwrap(), None);
            assert!(session.current.is_some());
            assert_eq!(session.check_expiry(&vault, cutoff).unwrap(), Some(source));
            assert!(session.current.is_none());
            assert!(vault.load().unwrap().is_none());
            assert_eq!(session.check_expiry(&vault, cutoff + 1).unwrap(), None);
            assert!(!session.restore(&vault).unwrap());
        }
    }

    #[test]
    fn saved_legacy_deadlines_are_preserved_and_never_relabelled_as_estimates() {
        let vault = Memory::default();
        let mut old = serde_json::to_value(example()).unwrap();
        old.as_object_mut().unwrap().remove("expirySource");
        vault.store(&serde_json::to_vec(&old).unwrap()).unwrap();
        let mut session = Session::default();
        assert!(!session.restore(&vault).unwrap());
        let identity = session.current.as_ref().unwrap();
        assert_eq!(identity.expiry_source, ExpirySource::Unknown);
        assert_eq!(identity.expires_at_ms, old["expiresAtMs"].as_u64());
        assert_eq!(
            session.check_expiry(&vault, u64::MAX).unwrap(),
            Some(ExpirySource::Unknown)
        );
        assert_eq!(session.check_expiry(&vault, u64::MAX).unwrap(), None);
    }

    #[test]
    fn expired_startup_deadline_is_recorded_once_and_logout_does_not_trigger_expiry() {
        let vault = Memory::default();
        let mut session = Session::default();
        let expired = Identity {
            expires_at_ms: Some(1),
            expiry_source: ExpirySource::Estimated,
            ..example()
        };
        vault.store(&serde_json::to_vec(&expired).unwrap()).unwrap();
        assert!(session.restore(&vault).unwrap());
        assert_eq!(
            session.check_expiry(&vault, 10).unwrap(),
            Some(ExpirySource::Estimated)
        );
        assert!(!session.restore(&vault).unwrap());
        assert_eq!(session.check_expiry(&vault, 10).unwrap(), None);
        session.signed_in(example());
        session.sign_out(&vault).unwrap();
        assert_eq!(session.check_expiry(&vault, u64::MAX).unwrap(), None);
    }

    #[test]
    fn a_lost_session_reconnects_once_and_never_in_a_loop() {
        let vault = Memory::default();
        let mut session = Session::default();
        let start = 1_000_000;
        assert!(!session.reconnect(start));
        session.signed_in(undated());
        assert!(!session.reconnect(start));
        session.rejected(&vault, &undated()).unwrap();
        assert!(session.reconnect(start));
        assert!(!session.reconnect(start + 1_000));
        // Spotify turns the new sign-in down straight away: leave it to the user.
        session.signed_in(undated());
        session.rejected(&vault, &undated()).unwrap();
        assert!(!session.reconnect(start + 5_000));
        assert!(!session.reconnect(start + RECONNECT_GAP_MS));
        // An hour later, a session that ends gets another try.
        session.signed_in(example());
        session.check_expiry(&vault, u64::MAX).unwrap();
        assert!(session.reconnect(start + 3_600_000));
        session.signed_in(undated());
        session.sign_out(&vault).unwrap();
        assert!(!session.reconnect(start + 9_000_000));
    }

    #[test]
    fn stale_failure_cannot_clear_another_session_but_current_401_removes_it() {
        let vault = Memory::default();
        let mut state = Session::default();
        let identity = example();
        state.signed_in(identity.clone());
        state.confirm(&vault, &identity).unwrap();
        state
            .rejected(
                &vault,
                &Identity {
                    access_token: "previous".into(),
                    ..identity.clone()
                },
            )
            .unwrap();
        assert!(vault.load().unwrap().is_some());
        assert!(state.rejected(&vault, &identity).unwrap());
        assert!(!state.rejected(&vault, &identity).unwrap());
        assert_eq!(state.check_expiry(&vault, u64::MAX).unwrap(), None);
        assert!(state.current.is_none());
        assert!(vault.load().unwrap().is_none());
    }
}
