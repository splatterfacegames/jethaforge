//! Versioned device/operator preference storage, after `PreferenceAdapter` in
//! `packages/ui/src/settings.ts`.
//!
//! A store maps `(namespace, version)` to a flat map of string keys to
//! [`PreferenceValue`]s. Documents and project state never go here.

use std::collections::{BTreeMap, HashMap};
use std::fmt;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// A stored value: boolean, number or string.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum PreferenceValue {
    Bool(bool),
    Number(f64),
    String(String),
}

impl From<bool> for PreferenceValue {
    fn from(value: bool) -> Self {
        Self::Bool(value)
    }
}

impl From<f64> for PreferenceValue {
    fn from(value: f64) -> Self {
        Self::Number(value)
    }
}

impl From<String> for PreferenceValue {
    fn from(value: String) -> Self {
        Self::String(value)
    }
}

impl From<&str> for PreferenceValue {
    fn from(value: &str) -> Self {
        Self::String(value.to_owned())
    }
}

pub type PreferenceValues = BTreeMap<String, PreferenceValue>;

#[derive(Debug)]
pub enum PreferenceError {
    Io(io::Error),
    Json(serde_json::Error),
    /// The stored data is not a flat map of booleans, numbers and strings.
    InvalidFormat,
}

impl fmt::Display for PreferenceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(error) => write!(f, "Could not access preferences: {error}"),
            Self::Json(error) => write!(f, "Could not parse preferences: {error}"),
            Self::InvalidFormat => f.write_str("Stored preferences have an invalid format."),
        }
    }
}

impl std::error::Error for PreferenceError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io(error) => Some(error),
            Self::Json(error) => Some(error),
            Self::InvalidFormat => None,
        }
    }
}

impl From<io::Error> for PreferenceError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

impl From<serde_json::Error> for PreferenceError {
    fn from(error: serde_json::Error) -> Self {
        Self::Json(error)
    }
}

/// Versioned storage for device and operator preferences.
pub trait PreferenceStore: Send + Sync {
    /// Reads the values of `namespace` at `version`; absent data reads as empty.
    fn read(&self, namespace: &str, version: u32) -> Result<PreferenceValues, PreferenceError>;
    /// Replaces the values of `namespace` at `version`.
    fn write(
        &self,
        namespace: &str,
        version: u32,
        values: &PreferenceValues,
    ) -> Result<(), PreferenceError>;
}

fn parse_values(raw: &str) -> Result<PreferenceValues, PreferenceError> {
    let value: Value = serde_json::from_str(raw)?;
    serde_json::from_value(value).map_err(|_| PreferenceError::InvalidFormat)
}

/// In-memory store for tests and headless consumers. Values are kept as JSON
/// text, so reads validate like persistent stores do.
#[derive(Debug, Default)]
pub struct MemoryPreferenceStore {
    entries: Mutex<HashMap<(String, u32), String>>,
}

impl MemoryPreferenceStore {
    pub fn new() -> Self {
        Self::default()
    }

    /// Stores raw JSON text, bypassing validation.
    pub fn write_raw(&self, namespace: &str, version: u32, raw: impl Into<String>) {
        self.lock()
            .insert((namespace.to_owned(), version), raw.into());
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, HashMap<(String, u32), String>> {
        self.entries
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

impl PreferenceStore for MemoryPreferenceStore {
    fn read(&self, namespace: &str, version: u32) -> Result<PreferenceValues, PreferenceError> {
        match self.lock().get(&(namespace.to_owned(), version)) {
            Some(raw) => parse_values(raw),
            None => Ok(PreferenceValues::new()),
        }
    }

    fn write(
        &self,
        namespace: &str,
        version: u32,
        values: &PreferenceValues,
    ) -> Result<(), PreferenceError> {
        let raw = serde_json::to_string(values)?;
        self.write_raw(namespace, version, raw);
        Ok(())
    }
}

/// One JSON file per namespace and version under a directory, written
/// atomically (temporary file, then rename).
#[derive(Debug, Clone)]
pub struct JsonFilePreferenceStore {
    directory: PathBuf,
}

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

impl JsonFilePreferenceStore {
    /// The directory is created on first write.
    pub fn new(directory: impl Into<PathBuf>) -> Self {
        Self {
            directory: directory.into(),
        }
    }

    pub fn directory(&self) -> &Path {
        &self.directory
    }

    /// The file holding `namespace` at `version`: the namespace with every byte
    /// outside `[A-Za-z0-9._-]` percent-encoded, then `.v<version>.json`.
    pub fn path_for(&self, namespace: &str, version: u32) -> PathBuf {
        let mut name = String::with_capacity(namespace.len() + 16);
        for byte in namespace.bytes() {
            if byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-') {
                name.push(byte as char);
            } else {
                name.push_str(&format!("%{byte:02X}"));
            }
        }
        name.push_str(&format!(".v{version}.json"));
        self.directory.join(name)
    }
}

impl PreferenceStore for JsonFilePreferenceStore {
    fn read(&self, namespace: &str, version: u32) -> Result<PreferenceValues, PreferenceError> {
        match fs::read_to_string(self.path_for(namespace, version)) {
            Ok(raw) => parse_values(&raw),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(PreferenceValues::new()),
            Err(error) => Err(error.into()),
        }
    }

    fn write(
        &self,
        namespace: &str,
        version: u32,
        values: &PreferenceValues,
    ) -> Result<(), PreferenceError> {
        let raw = serde_json::to_vec_pretty(values)?;
        fs::create_dir_all(&self.directory)?;
        let path = self.path_for(namespace, version);
        let mut temp_name = path
            .file_name()
            .map(|n| n.to_os_string())
            .unwrap_or_default();
        temp_name.push(format!(
            ".tmp-{}-{}",
            std::process::id(),
            TEMP_COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        let temp = path.with_file_name(temp_name);
        let result = (|| {
            let mut file = fs::File::create(&temp)?;
            file.write_all(&raw)?;
            file.sync_all()?;
            drop(file);
            fs::rename(&temp, &path)
        })();
        if result.is_err() {
            let _ = fs::remove_file(&temp);
        }
        result.map_err(Into::into)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(label: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "jf-prefs-{label}-{}-{}",
            std::process::id(),
            TEMP_COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&dir);
        dir
    }

    fn sample() -> PreferenceValues {
        PreferenceValues::from([
            ("flag".to_owned(), true.into()),
            ("count".to_owned(), 2.5.into()),
            ("name".to_owned(), "text".into()),
        ])
    }

    #[test]
    fn memory_store_round_trips_by_namespace_and_version() {
        let store = MemoryPreferenceStore::new();
        store.write("app", 1, &sample()).unwrap();
        assert_eq!(store.read("app", 1).unwrap(), sample());
        assert!(store.read("app", 2).unwrap().is_empty());
        assert!(store.read("other", 1).unwrap().is_empty());
        store.write_raw("bad", 1, "[1, 2]");
        assert!(matches!(
            store.read("bad", 1),
            Err(PreferenceError::InvalidFormat)
        ));
        store.write_raw("bad", 1, "{\"nested\": {}}");
        assert!(matches!(
            store.read("bad", 1),
            Err(PreferenceError::InvalidFormat)
        ));
        store.write_raw("bad", 1, "{oops");
        assert!(matches!(
            store.read("bad", 1),
            Err(PreferenceError::Json(_))
        ));
    }

    #[test]
    fn json_file_store_writes_one_file_per_namespace_atomically() {
        let dir = temp_dir("file");
        let store = JsonFilePreferenceStore::new(&dir);
        assert!(
            store
                .read("app:layouts:default:main", 1)
                .unwrap()
                .is_empty()
        );
        store
            .write("app:layouts:default:main", 1, &sample())
            .unwrap();
        store
            .write("app:layouts:default:main", 1, &sample())
            .unwrap();
        assert_eq!(store.read("app:layouts:default:main", 1).unwrap(), sample());
        let path = store.path_for("app:layouts:default:main", 1);
        assert_eq!(
            path.file_name().unwrap(),
            "app%3Alayouts%3Adefault%3Amain.v1.json"
        );
        assert_ne!(store.path_for("a/b", 1), store.path_for("a%2Fb", 1));
        let files: Vec<_> = fs::read_dir(&dir)
            .unwrap()
            .map(|entry| entry.unwrap().file_name())
            .collect();
        assert_eq!(files, [path.file_name().unwrap().to_owned()]);

        fs::write(&path, "{\"x\": null}").unwrap();
        assert!(matches!(
            store.read("app:layouts:default:main", 1),
            Err(PreferenceError::InvalidFormat)
        ));
        fs::remove_dir_all(&dir).unwrap();
    }
}
