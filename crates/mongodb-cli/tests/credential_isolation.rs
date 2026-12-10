use keyring::credential::{Credential, CredentialApi, CredentialBuilderApi};
use mongodb_cli::args::CredentialBackend;
use mongodb_cli::config::open_credential_store;
use std::{
    any::Any,
    collections::BTreeMap,
    sync::{Arc, Mutex},
};

type Items = Arc<Mutex<BTreeMap<(String, String), Vec<u8>>>>;
#[derive(Default)]
struct Builder(Items);
struct Entry {
    items: Items,
    key: (String, String),
}
impl CredentialBuilderApi for Builder {
    fn build(
        &self,
        _target: Option<&str>,
        service: &str,
        user: &str,
    ) -> keyring::Result<Box<Credential>> {
        Ok(Box::new(Entry {
            items: self.0.clone(),
            key: (service.into(), user.into()),
        }))
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
}
impl CredentialApi for Entry {
    fn set_secret(&self, secret: &[u8]) -> keyring::Result<()> {
        self.items
            .lock()
            .unwrap()
            .insert(self.key.clone(), secret.into());
        Ok(())
    }
    fn get_secret(&self) -> keyring::Result<Vec<u8>> {
        self.items
            .lock()
            .unwrap()
            .get(&self.key)
            .cloned()
            .ok_or(keyring::Error::NoEntry)
    }
    fn delete_credential(&self) -> keyring::Result<()> {
        self.items
            .lock()
            .unwrap()
            .remove(&self.key)
            .map(|_| ())
            .ok_or(keyring::Error::NoEntry)
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// The builder is local to this test executable. Native keyring calls never reach an OS vault.
#[test]
fn same_directory_and_profile_cannot_cross_namespaces_or_adopt_legacy_entries() {
    let directory = tempfile::tempdir().unwrap();
    let left = directory.path().join("one.toml");
    let right = directory.path().join("two.toml");
    let builder = Builder::default();
    let native = builder.0.clone();
    keyring::set_default_credential_builder(Box::new(builder));
    let old_file = directory.path().join("credentials.toml");
    std::fs::write(&old_file, "same='unowned-old-value'").unwrap();
    for backend in [CredentialBackend::File, CredentialBackend::Keychain] {
        let a = open_credential_store(backend, &left).unwrap();
        let b = open_credential_store(backend, &right).unwrap();
        for account in ["same", "same/atlas"] {
            let legacy = ("mongodb-cli".into(), account.to_owned());
            native
                .lock()
                .unwrap()
                .insert(legacy.clone(), b"legacy".to_vec());
            assert_eq!(a.get(account).unwrap(), None);
            assert_eq!(b.get(account).unwrap(), None);
            a.set(account, "first").unwrap();
            b.set(account, "second").unwrap();
            assert_eq!(a.get(account).unwrap().as_deref(), Some("first"));
            a.delete(account).unwrap();
            assert_eq!(a.get(account).unwrap(), None);
            assert_eq!(b.get(account).unwrap().as_deref(), Some("second"));
            assert_eq!(native.lock().unwrap()[&legacy], b"legacy");
        }
    }
    assert_eq!(
        std::fs::read_to_string(old_file).unwrap(),
        "same='unowned-old-value'"
    );
}
