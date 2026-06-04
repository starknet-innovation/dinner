//! In-memory job + activity store. Backs the async disclose flow and the UI's
//! live "activity" feed. Mock and real provers feed the same store, so the UI
//! is identical before and after live proving is plugged in.

use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicU64, Ordering};

use serde::Serialize;
use tokio::sync::RwLock;

use crate::prover::ProofKind;

/// Lifecycle of a proving job, surfaced to the web app's poller and our UI.
#[derive(Clone, Copy, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum JobStatus {
    Proving,
    Submitting,
    Done,
    Failed,
}

#[derive(Clone, Debug, Serialize)]
pub struct Job {
    pub job_id: String,
    pub kind: String,
    pub status: JobStatus,
    pub player_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tx_hash: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

/// One entry in the companion's activity feed (what the UI lists).
#[derive(Clone, Debug, Serialize)]
pub struct Activity {
    pub seq: u64,
    pub kind: String,
    pub status: JobStatus,
    pub player_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tx_hash: Option<String>,
}

const ACTIVITY_CAP: usize = 100;

#[derive(Default)]
struct Inner {
    jobs: HashMap<String, Job>,
    activity: VecDeque<Activity>,
}

pub struct Jobs {
    inner: RwLock<Inner>,
    seq: AtomicU64,
}

impl Jobs {
    pub fn new() -> Self {
        Jobs { inner: RwLock::new(Inner::default()), seq: AtomicU64::new(0) }
    }

    fn next_seq(&self) -> u64 {
        self.seq.fetch_add(1, Ordering::Relaxed)
    }

    /// Create a job in `Proving` and return its id (e.g. `d0`, `j1`).
    pub async fn create(&self, kind: ProofKind, player_id: String) -> String {
        let n = self.next_seq();
        let prefix = match kind {
            ProofKind::Join => 'j',
            ProofKind::Disclose => 'd',
        };
        let job_id = format!("{prefix}{n}");
        let job = Job {
            job_id: job_id.clone(),
            kind: kind.label().to_string(),
            status: JobStatus::Proving,
            player_id,
            tx_hash: None,
            error: None,
        };
        let mut g = self.inner.write().await;
        g.jobs.insert(job_id.clone(), job.clone());
        push_activity(&mut g, &job);
        job_id
    }

    pub async fn set_status(&self, job_id: &str, status: JobStatus) {
        let mut g = self.inner.write().await;
        if let Some(j) = g.jobs.get_mut(job_id) {
            j.status = status;
            let snap = j.clone();
            push_activity(&mut g, &snap);
        }
    }

    pub async fn finish(&self, job_id: &str, tx_hash: String) {
        let mut g = self.inner.write().await;
        if let Some(j) = g.jobs.get_mut(job_id) {
            j.status = JobStatus::Done;
            j.tx_hash = Some(tx_hash);
            let snap = j.clone();
            push_activity(&mut g, &snap);
        }
    }

    pub async fn fail(&self, job_id: &str, error: String) {
        let mut g = self.inner.write().await;
        if let Some(j) = g.jobs.get_mut(job_id) {
            j.status = JobStatus::Failed;
            j.error = Some(error);
            let snap = j.clone();
            push_activity(&mut g, &snap);
        }
    }

    pub async fn get(&self, job_id: &str) -> Option<Job> {
        self.inner.read().await.jobs.get(job_id).cloned()
    }

    /// Most-recent-first activity for the UI feed.
    pub async fn recent_activity(&self) -> Vec<Activity> {
        let g = self.inner.read().await;
        g.activity.iter().rev().cloned().collect()
    }
}

fn push_activity(inner: &mut Inner, job: &Job) {
    let seq = inner.activity.back().map(|a| a.seq + 1).unwrap_or(0);
    inner.activity.push_back(Activity {
        seq,
        kind: job.kind.clone(),
        status: job.status,
        player_id: job.player_id.clone(),
        tx_hash: job.tx_hash.clone(),
    });
    while inner.activity.len() > ACTIVITY_CAP {
        inner.activity.pop_front();
    }
}
