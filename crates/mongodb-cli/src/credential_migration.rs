use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::args::CredentialBackend;
use crate::config::{ConfigFile, CredentialStore, open_credential_store};

/// A saved source takes precedence over the default for the individual account.
pub(crate) struct RoutedStore {
    default: CredentialBackend,
    sources: BTreeMap<String, CredentialBackend>,
    path: PathBuf,
}

impl RoutedStore {
    pub fn new(config: &ConfigFile, path: &Path) -> Result<Self, String> {
        Ok(Self {
            default: config.credential_backend()?,
            sources: config.credential_sources.clone(),
            path: path.to_owned(),
        })
    }

    pub fn backend(&self, account: &str) -> CredentialBackend {
        self.sources.get(account).copied().unwrap_or(self.default)
    }

    fn store(&self, account: &str) -> Result<Box<dyn CredentialStore>, String> {
        open_credential_store(self.backend(account), &self.path)
    }
}

impl CredentialStore for RoutedStore {
    fn get(&self, account: &str) -> Result<Option<String>, String> {
        self.store(account)?.get(account)
    }
    fn set(&self, account: &str, value: &str) -> Result<(), String> {
        self.store(account)?.set(account, value)
    }
    fn delete(&self, account: &str) -> Result<(), String> {
        self.store(account)?.delete(account)
    }
}

fn same_entries(left: CredentialBackend, right: CredentialBackend) -> bool {
    // security and the native keychain address the same service and account.
    (left == CredentialBackend::File) == (right == CredentialBackend::File)
}

#[derive(Default, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Migration {
    pub moved: usize,
    pub missing: usize,
    pub kept_in_config: usize,
}

fn restore(
    store: &dyn CredentialStore,
    backups: &[(String, Option<String>)],
    failure: String,
) -> String {
    let mut unrestored = Vec::new();
    for (account, previous) in backups.iter().rev() {
        let restored = match previous {
            Some(value) => store.set(account, value),
            None => store.delete(account),
        };
        if restored.is_err() || store.get(account).ok().as_ref() != Some(previous) {
            unrestored.push(account.as_str());
        }
    }
    if unrestored.is_empty() {
        format!("{failure}; destination changes rolled back")
    } else {
        format!(
            "{failure}; failed to restore destination account(s): {}",
            unrestored.join(", ")
        )
    }
}

/// Persist one login to its routed account. Configuration advertises the source
/// only after the store confirms that the exact credential was written.
pub(crate) fn save_login(
    config: &mut ConfigFile,
    path: &Path,
    store: &dyn CredentialStore,
    account: &str,
    value: &str,
) -> Result<(), String> {
    let backend = config
        .credential_sources
        .get(account)
        .copied()
        .unwrap_or(config.credential_backend()?);
    let previous = store
        .get(account)
        .map_err(|_| format!("cannot read account '{account}' before storing credentials"))?;
    let backups = [(account.to_owned(), previous)];
    if store.set(account, value).is_err()
        || !store
            .get(account)
            .is_ok_and(|actual| actual.as_deref() == Some(value))
    {
        return Err(restore(
            store,
            &backups,
            format!("could not verify credential write for '{account}'"),
        ));
    }
    config
        .credential_sources
        .insert(account.to_owned(), backend);
    if let Err(error) = config.save(path) {
        return Err(restore(
            store,
            &backups,
            format!("failed to save configuration ({error}); rolling back credential change"),
        ));
    }
    Ok(())
}

/// Switch references in one atomic config write, after verifying every copy. Persist
/// pending cleanup so an interrupted or failed source deletion can be retried.
pub(crate) fn change<'a>(
    config: &mut ConfigFile,
    path: &Path,
    target: CredentialBackend,
    migrate: bool,
    open: impl Fn(CredentialBackend) -> Result<Box<dyn CredentialStore + 'a>, String>,
) -> Result<(Migration, Vec<String>), String> {
    let previous = config.credential_backend()?;
    let mut next = config.clone();
    let mut counts = Migration::default();
    let mut copies = Vec::new();
    let mut warnings = Vec::new();
    let destination = open(target)?;

    for account in config.profiles.iter().flat_map(|(name, p)| {
        [
            (p.target.is_some() && !p.connection_in_config).then(|| name.clone()),
            p.atlas.then(|| crate::config::atlas_account(name)),
        ]
        .into_iter()
        .flatten()
    }) {
        let source = config
            .credential_sources
            .get(&account)
            .copied()
            .unwrap_or(previous);
        if !migrate {
            let retained = if same_entries(source, target) {
                target
            } else {
                source
            };
            next.credential_sources.insert(account, retained);
            continue;
        }
        let shared = same_entries(source, target);
        if shared && account.ends_with("/atlas") {
            next.credential_sources.insert(account, target);
            continue;
        }
        let reader = if shared { target } else { source };
        let value = open(reader)?
            .get(&account)
            .map_err(|_| format!("cannot read source account '{account}'"))?;
        let Some(value) = value else {
            // An unrelated value at the destination must never be selected.
            counts.missing += 1;
            next.credential_sources.insert(account, source);
            continue;
        };
        if !account.ends_with("/atlas") && crate::config::is_secret_free(&value) {
            // Preserve secret-free connection strings inline without a keychain prompt.
            let profile = next.profiles.get_mut(&account).expect("source profile");
            profile.target = Some(value);
            profile.connection_in_config = true;
            next.credential_sources.remove(&account);
            next.queue_cleanup(&account, source);
            counts.kept_in_config += 1;
            continue;
        }
        if !shared {
            let backup = destination
                .get(&account)
                .map_err(|_| format!("cannot back up destination account '{account}'"))?;
            copies.push((account.clone(), value, backup));
            counts.moved += 1;
        }
        next.credential_sources.insert(account.clone(), target);
        if !shared {
            next.queue_cleanup(&account, source);
        }
    }

    let mut backups = Vec::new();
    for (account, value, backup) in copies {
        backups.push((account.clone(), backup));
        if destination.set(&account, &value).is_err()
            || !destination
                .get(&account)
                .is_ok_and(|actual| actual.as_deref() == Some(value.as_str()))
        {
            return Err(restore(
                &*destination,
                &backups,
                format!(
                    "could not verify destination account '{account}'; configuration and source credentials were retained"
                ),
            ));
        }
    }
    next.credential_store = Some(target);
    if let Err(error) = next.save(path) {
        return Err(restore(&*destination, &backups, error));
    }
    *config = next;
    if migrate && !config.pending_credential_cleanup.is_empty() {
        let mut cleaned = config.clone();
        for (account, stores) in &config.pending_credential_cleanup {
            let mut remaining = Vec::new();
            for &source in stores {
                let active = config
                    .credential_sources
                    .get(account)
                    .copied()
                    .unwrap_or(target);
                if !config
                    .profiles
                    .get(account)
                    .is_some_and(|p| p.connection_in_config)
                    && same_entries(source, active)
                {
                    continue;
                }
                let deleted = open(source).and_then(|store| {
                    store.delete(account)?;
                    if store.get(account)?.is_some() {
                        return Err("source entry still exists".into());
                    }
                    Ok(())
                });
                if deleted.is_err() {
                    remaining.push(source);
                    warnings.push(format!(
                        "source cleanup pending for '{account}'; retry with --migrate"
                    ));
                }
            }
            if remaining.is_empty() {
                cleaned.pending_credential_cleanup.remove(account);
            } else {
                cleaned
                    .pending_credential_cleanup
                    .insert(account.clone(), remaining);
            }
        }
        if cleaned.pending_credential_cleanup != config.pending_credential_cleanup {
            match cleaned.save(path) {
                Ok(()) => *config = cleaned,
                Err(_) => warnings.push(
                    "credentials migrated; retry with --migrate to finalize cleanup records".into(),
                ),
            }
        }
    }
    Ok((counts, warnings))
}

impl ConfigFile {
    pub(crate) fn queue_cleanup(&mut self, account: &str, source: CredentialBackend) {
        let stores = self
            .pending_credential_cleanup
            .entry(account.to_owned())
            .or_default();
        if !stores.iter().any(|&store| same_entries(source, store)) {
            stores.push(source);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{cell::RefCell, rc::Rc};
    #[derive(Default)]
    struct State {
        entries: BTreeMap<String, String>,
        fault: Option<(&'static str, String)>,
    }
    #[derive(Default, Clone)]
    struct Store(Rc<RefCell<State>>);
    impl Store {
        fn fail(&self, stage: &'static str, account: &str) {
            self.0.borrow_mut().fault = Some((stage, account.into()));
        }
        fn take_fault(&self, stage: &str, account: &str) -> bool {
            let mut state = self.0.borrow_mut();
            if state
                .fault
                .as_ref()
                .is_some_and(|(s, k)| *s == stage && k == account)
            {
                state.fault = None;
                true
            } else {
                false
            }
        }
    }
    impl CredentialStore for Store {
        fn get(&self, n: &str) -> Result<Option<String>, String> {
            if self.take_fault("read", n) {
                return Err("fake-private-detail".into());
            }
            Ok(self.0.borrow().entries.get(n).cloned())
        }
        fn set(&self, n: &str, v: &str) -> Result<(), String> {
            let result = if self.take_fault("mismatch", n) {
                "unexpected"
            } else {
                v
            };
            self.0.borrow_mut().entries.insert(n.into(), result.into());
            if self.take_fault("write", n) {
                return Err("fake-private-detail".into());
            }
            Ok(())
        }
        fn delete(&self, n: &str) -> Result<(), String> {
            if self.take_fault("delete", n) {
                return Err("fake-private-detail".into());
            }
            self.0.borrow_mut().entries.remove(n);
            Ok(())
        }
    }

    struct Fixture {
        old: Store,
        new: Store,
        config: ConfigFile,
        dir: tempfile::TempDir,
    }
    impl Fixture {
        fn new() -> Self {
            let mut f = Self {
                old: Store::default(),
                new: Store::default(),
                config: ConfigFile::default(),
                dir: tempfile::tempdir().unwrap(),
            };
            for name in ["a", "b", "missing"] {
                f.config
                    .add_profile(name, crate::args::Access::ReadOnly)
                    .unwrap();
                f.config.profiles.get_mut(name).unwrap().target = Some("mongodb://host".into());
                f.config
                    .credential_sources
                    .insert(name.into(), CredentialBackend::File);
            }
            f.old
                .set("a", "mongodb://user:private-credential-a@host")
                .unwrap();
            f.old
                .set("b", "mongodb://user:private-credential-b@host")
                .unwrap();
            f.new.set("a", "prior-a").unwrap();
            f.new.set("missing", "unrelated").unwrap();
            f.config.profiles.get_mut("b").unwrap().atlas = true;
            f.config
                .credential_sources
                .insert("b/atlas".into(), CredentialBackend::File);
            f.old.set("b/atlas", "private-credential-atlas").unwrap();
            f.config
                .add_profile("inline", crate::args::Access::ReadOnly)
                .unwrap();
            f.config.profiles.get_mut("inline").unwrap().target = Some("mongodb://local".into());
            f.config
                .credential_sources
                .insert("inline".into(), CredentialBackend::File);
            f.old.set("inline", "mongodb://local").unwrap();
            f
        }
        fn change(
            &mut self,
            path: &Path,
            migrate: bool,
        ) -> Result<(Migration, Vec<String>), String> {
            let (old, new) = (self.old.clone(), self.new.clone());
            change(
                &mut self.config,
                path,
                CredentialBackend::Keychain,
                migrate,
                move |backend| {
                    Ok(Box::new(if backend == CredentialBackend::File {
                        old.clone()
                    } else {
                        new.clone()
                    }))
                },
            )
        }
    }

    #[test]
    fn verified_copies_commit_once_then_cleanup_can_be_retried() {
        let mut f = Fixture::new();
        let path = f.dir.path().join("config.toml");
        let (counts, _) = f.change(&path, false).unwrap();
        assert_eq!(counts.moved, 0);
        assert_eq!(f.new.get("a").unwrap().as_deref(), Some("prior-a"));
        assert_eq!(
            ConfigFile::load(&path).unwrap().credential_sources["a"],
            CredentialBackend::File
        );
        f.old.fail("delete", "b");
        let (counts, warnings) = f.change(&path, true).unwrap();
        assert_eq!(counts.missing, 1);
        assert_eq!(counts.moved, 3);
        assert!(warnings.iter().any(|w| w.contains("cleanup pending")));
        assert!(f.old.get("a").unwrap().is_none());
        assert!(f.old.get("b").unwrap().is_some());
        assert_eq!(
            f.new.get("a").unwrap().as_deref(),
            Some("mongodb://user:private-credential-a@host")
        );
        assert_eq!(
            f.config.credential_sources["missing"],
            CredentialBackend::File
        );
        assert_eq!(counts.kept_in_config, 1);
        assert!(f.config.profiles["inline"].connection_in_config);
        assert!(f.old.get("inline").unwrap().is_none());
        assert_eq!(
            f.new.get("b/atlas").unwrap().as_deref(),
            Some("private-credential-atlas")
        );
        f.config = ConfigFile::load(&path).unwrap();
        assert!(f.config.pending_credential_cleanup.contains_key("b"));
        assert_eq!(f.change(&path, true).unwrap().0.moved, 0);
        assert!(f.old.get("b").unwrap().is_none());
        assert!(
            ConfigFile::load(&path)
                .unwrap()
                .pending_credential_cleanup
                .is_empty()
        );
        let text = std::fs::read_to_string(path).unwrap();
        assert!(!text.contains("private-credential"));
    }

    #[test]
    fn source_backup_write_readback_and_config_failures_preserve_both_stores() {
        for stage in ["source", "backup", "write", "mismatch", "config"] {
            let mut f = Fixture::new();
            let path = if stage == "config" {
                f.dir.path().to_owned()
            } else {
                f.dir.path().join("config.toml")
            };
            match stage {
                "source" => f.old.fail("read", "b/atlas"),
                "backup" => f.new.fail("read", "b/atlas"),
                "config" => {}
                stage => f.new.fail(stage, "b/atlas"),
            }
            let before_old = f.old.0.borrow().entries.clone();
            let before_new = f.new.0.borrow().entries.clone();
            let error = f
                .change(&path, true)
                .err()
                .expect("fault must abort migration");
            assert!(
                !error.contains("private-credential") && !error.contains("fake-private-detail")
            );
            assert_eq!(f.old.0.borrow().entries, before_old, "{stage}");
            assert_eq!(f.new.0.borrow().entries, before_new, "{stage}");
            assert_eq!(f.config.credential_sources["a"], CredentialBackend::File);
            assert!(!path.is_file());
        }
    }
}
