use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::{fs, io::Write, path::Path};

#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub discord: bool,
    pub discord_id: String,
    pub discord_art: bool,
    pub lastfm: bool,
    pub api_key: String,
}

pub const POLL_SECONDS: u64 = 2;

pub fn validate(settings: &Settings) -> Result<()> {
    if settings.discord && settings.discord_id.parse::<u64>().unwrap_or(0) == 0 {
        bail!("Enter your numeric Discord Application ID first");
    }
    Ok(())
}

pub fn read<T: DeserializeOwned + Default>(path: &Path) -> Result<T> {
    match fs::read(path) {
        Ok(contents) => Ok(serde_json::from_slice(&contents)
            .with_context(|| format!("Invalid data in {}", path.display()))?),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(T::default()),
        Err(error) => Err(error.into()),
    }
}

pub fn atomic(path: &Path, contents: &[u8], replace: bool) -> Result<()> {
    let folder = path.parent().context("Missing parent folder")?;
    fs::create_dir_all(folder)?;
    let mut temporary = tempfile::NamedTempFile::new_in(folder)?;
    temporary.write_all(contents)?;
    temporary.as_file().sync_all()?;
    if replace {
        temporary.persist(path)?;
    } else {
        temporary.persist_noclobber(path)?;
    }
    Ok(())
}

pub fn save(path: &Path, value: &impl Serialize) -> Result<()> {
    atomic(path, &serde_json::to_vec_pretty(value)?, true)
}

#[cfg(windows)]
fn entry(name: &str) -> Result<keyring_core::Entry> {
    use keyring_core::api::CredentialStoreApi;

    let store = windows_native_keyring_store::Store::new()?;
    Ok(store.build("tech.clyvora.Auxnote.Integrations", name, None)?)
}

#[cfg(windows)]
pub fn credential(name: &str) -> Result<Option<String>> {
    match entry(name)?.get_password() {
        Ok(value) => Ok(Some(value)),
        Err(keyring_core::Error::NoEntry) => Ok(None),
        Err(error) => Err(error.into()),
    }
}

#[cfg(windows)]
pub fn store(name: &str, value: Option<&str>) -> Result<()> {
    let entry = entry(name)?;
    match value {
        Some(value) => Ok(entry.set_password(value)?),
        None => match entry.delete_credential() {
            Ok(()) | Err(keyring_core::Error::NoEntry) => Ok(()),
            Err(error) => Err(error.into()),
        },
    }
}

#[cfg(not(windows))]
pub fn credential(_: &str) -> Result<Option<String>> {
    bail!("Windows Credential Manager is required")
}
#[cfg(not(windows))]
pub fn store(_: &str, _: Option<&str>) -> Result<()> {
    bail!("Windows Credential Manager is required")
}
