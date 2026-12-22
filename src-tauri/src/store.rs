//! Settings (plain JSON in the app config dir) and secrets (OS credential vault).
//!
//! Secrets never touch disk as files: on Windows they live in Credential Manager
//! (generic credentials named `...igsync`), on macOS in the Keychain.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::PathBuf;

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

const SERVICE: &str = "igsync";
pub const IGP_PASSWORD: &str = "igpsport-password";
pub const ICU_API_KEY: &str = "intervals-api-key";

#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(default)]
pub struct Settings {
    pub igp_user: String,
    pub preferences: crate::preferences::Preferences,
    /// intervals.icu event id → iGPSPORT workoutId, so re-runs skip what's already there.
    pub uploaded: BTreeMap<String, i64>,
    /// intervals.icu event id → fingerprint of the workout as last sent, to spot edits since.
    pub sent: BTreeMap<String, String>,
    /// Fingerprint of the detail read back from iGPSPORT after sending.
    pub verified: BTreeMap<String, String>,
    /// intervals.icu event id → the iGPSPORT workouts that existed before an upload whose
    /// outcome isn't known, so a retry can find what it created.
    pub unconfirmed: BTreeMap<String, BTreeSet<i64>>,
}

fn settings_path(app: &AppHandle) -> Result<PathBuf> {
    let dir = app.path().app_config_dir().context("no app config dir")?;
    Ok(dir.join("settings.json"))
}

pub fn load(app: &AppHandle) -> Result<Settings> {
    let path = settings_path(app)?;
    match fs::read_to_string(&path) {
        Ok(text) => serde_json::from_str(&text).with_context(|| format!("corrupt {}", path.display())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Settings::default()),
        Err(e) => Err(e).with_context(|| format!("cannot read {}", path.display())),
    }
}

pub fn save(app: &AppHandle, settings: &Settings) -> Result<()> {
    let path = settings_path(app)?;
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("json.tmp");
    fs::write(&tmp, serde_json::to_vec_pretty(settings)?)?;
    fs::rename(&tmp, &path)?;
    Ok(())
}

fn entry(key: &str) -> Result<keyring::Entry> {
    keyring::Entry::new(SERVICE, key).context("cannot open the OS credential store")
}

pub fn get_secret(key: &str) -> Result<Option<String>> {
    match entry(key)?.get_password() {
        Ok(v) => Ok(Some(v)),
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(e) => Err(e).context("cannot read from the OS credential store"),
    }
}

pub fn set_secret(key: &str, value: &str) -> Result<()> {
    entry(key)?
        .set_password(value)
        .context("cannot write to the OS credential store")
}

pub fn delete_secret(key: &str) -> Result<()> {
    match entry(key)?.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        Err(e) => Err(e).context("cannot delete from the OS credential store"),
    }
}
