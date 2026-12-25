//! SSC's session only. The frontend receives sign-in status, never a stored credential.
use crate::auth::Identity;
use crate::error::{Error, Result};

pub trait Vault {
    fn load(&self) -> Result<Option<Vec<u8>>>;
    fn store(&self, bytes: &[u8]) -> Result<()>;
    fn remove(&self) -> Result<()>;
}

pub struct SystemVault;

#[cfg(target_os = "macos")]
struct Keychain<'a>(&'a str);

#[cfg(target_os = "macos")]
mod mac {
    use super::*;
    use security_framework::passwords::{
        delete_generic_password, get_generic_password, set_generic_password,
    };
    use security_framework_sys::base::errSecItemNotFound;

    const SSC: Keychain = Keychain("local.ssc.app.session.v1");
    const ACCOUNT: &str = "spotify";

    impl Vault for SystemVault {
        fn load(&self) -> Result<Option<Vec<u8>>> {
            SSC.load()
        }
        fn store(&self, bytes: &[u8]) -> Result<()> {
            SSC.store(bytes)
        }
        fn remove(&self) -> Result<()> {
            SSC.remove()
        }
    }

    impl Vault for Keychain<'_> {
        fn load(&self) -> Result<Option<Vec<u8>>> {
            match get_generic_password(self.0, ACCOUNT) {
                Ok(bytes) => Ok(Some(bytes)),
                Err(e) if e.code() == errSecItemNotFound => Ok(None),
                Err(_) => Err(Error::Other(
                    "SSC couldn’t read its saved session from Keychain. Sign in to continue."
                        .into(),
                )),
            }
        }

        fn store(&self, bytes: &[u8]) -> Result<()> {
            set_generic_password(self.0, ACCOUNT, bytes).map_err(|_| {
                Error::Other(
                    "Keychain is unavailable. SSC will stay signed in for this session only."
                        .into(),
                )
            })
        }

        fn remove(&self) -> Result<()> {
            match delete_generic_password(self.0, ACCOUNT) {
                Ok(()) => Ok(()),
                Err(e) if e.code() == errSecItemNotFound => Ok(()),
                Err(_) => Err(Error::Other("SSC couldn’t remove its saved session. Allow Keychain access and try signing out again.".into())),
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
    saved: bool,
}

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
        let Ok(identity) = serde_json::from_slice::<Identity>(&bytes) else {
            vault.remove()?;
            return Ok(false);
        };
        if !identity.complete() {
            vault.remove()?;
            return Ok(false);
        }
        if !identity.usable() {
            vault.remove()?;
            return Ok(true);
        }
        self.current = Some(identity);
        self.saved = true;
        Ok(false)
    }

    pub fn signed_in(&mut self, identity: Identity) {
        self.checked = true;
        self.current = Some(identity);
        self.saved = false;
    }

    // Save only after Spotify has returned the user's profile for this exact session.
    pub fn confirm(&mut self, vault: &impl Vault, identity: &Identity) -> Result<()> {
        if self.saved || !identity.usable() || self.current.as_ref() != Some(identity) {
            return Ok(());
        }
        let bytes = serde_json::to_vec(identity)
            .map_err(|_| Error::Other("Couldn’t save the Spotify session.".into()))?;
        vault.store(&bytes)?;
        self.saved = true;
        Ok(())
    }

    pub fn sign_out(&mut self, vault: &impl Vault) -> Result<()> {
        vault.remove()?;
        self.checked = true;
        self.current = None;
        self.saved = false;
        Ok(())
    }

    // An old in-flight request must not sign a newer account out.
    pub fn rejected(&mut self, vault: &impl Vault, identity: &Identity) -> Result<()> {
        if self.current.as_ref() == Some(identity) {
            self.current = None;
            self.saved = false;
            vault.remove()?;
        }
        Ok(())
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
            expires_at_ms: crate::auth::now_ms() + 120_000,
            anonymous: false,
        }
    }

    #[cfg(target_os = "macos")]
    #[test]
    #[ignore = "requires an unlocked user Keychain"]
    fn mac_keychain_round_trip_with_a_disposable_entry() {
        let service = format!("local.ssc.app.test.{}", uuid::Uuid::new_v4());
        let vault = Keychain(&service);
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
                    expires_at_ms: 0,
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
        state.rejected(&vault, &identity).unwrap();
        assert!(state.current.is_none());
        assert!(vault.load().unwrap().is_none());
    }
}
