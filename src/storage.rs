//! Local storage of every proving job: the received payload, the generated
//! proof, and metadata (timestamp, proof-generation time, network, status).
//!
//! One JSON file per job under `data_dir/storage/`. Not explorable via the API
//! yet — kept for audit/replay and surfaced only as aggregate stats the user
//! can clear from Settings.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// A persisted record of one proving job.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ProofRecord {
    pub job_id: String,
    #[serde(default)]
    pub label: Option<String>,
    pub network: String,
    /// Unix-epoch milliseconds the job was created.
    pub created_at_ms: u128,
    /// Wall-clock proof-generation time, milliseconds.
    pub prove_ms: u128,
    pub status: String,
    /// The received payload (kept verbatim).
    pub payload: Value,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub proof: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

/// Aggregate storage usage (the only thing surfaced to the UI for now).
#[derive(Clone, Debug, Serialize)]
pub struct StorageStats {
    pub records: u64,
    pub bytes: u64,
}

pub struct Storage {
    dir: PathBuf,
}

impl Storage {
    pub fn new(dir: PathBuf) -> Self {
        let _ = std::fs::create_dir_all(&dir);
        Storage { dir }
    }

    /// Persist a record (best-effort; storage failures never block proving).
    pub fn save(&self, rec: &ProofRecord) {
        let path = self.dir.join(format!("{}.json", rec.job_id));
        if let Ok(s) = serde_json::to_string_pretty(rec) {
            let _ = std::fs::write(path, s);
        }
    }

    pub fn stats(&self) -> StorageStats {
        let (mut records, mut bytes) = (0u64, 0u64);
        if let Ok(rd) = std::fs::read_dir(&self.dir) {
            for e in rd.flatten() {
                if e.path().extension().map(|x| x == "json").unwrap_or(false) {
                    records += 1;
                    if let Ok(m) = e.metadata() {
                        bytes += m.len();
                    }
                }
            }
        }
        StorageStats { records, bytes }
    }

    /// Delete all stored records; returns how many were removed.
    pub fn clear(&self) -> u64 {
        let mut n = 0;
        if let Ok(rd) = std::fs::read_dir(&self.dir) {
            for e in rd.flatten() {
                if e.path().extension().map(|x| x == "json").unwrap_or(false)
                    && std::fs::remove_file(e.path()).is_ok()
                {
                    n += 1;
                }
            }
        }
        n
    }
}
