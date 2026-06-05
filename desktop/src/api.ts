// Thin wrappers over the Tauri IPC commands exposed by src-tauri/src/lib.rs.
// The companion's own UI talks to the core over IPC; external web apps use the
// HTTP server (http://127.0.0.1:9909) instead. Settings (which carry API keys)
// are IPC-only and never exposed over HTTP.

import { invoke } from "@tauri-apps/api/core";

export interface Status {
  prover: string;
  ready: boolean;
  version: string;
  bind: string;
  url: string;
}

export type JobStatus = "queued" | "proving" | "succeeded" | "failed";

export interface Activity {
  seq: number;
  job_id: string;
  status: JobStatus;
  started_at_ms: number;
  label?: string;
}

export interface NetworkConfig {
  rpc_url: string;
  prover_url: string;
  prover_api_key: string;
}

export interface Settings {
  mainnet: NetworkConfig;
  testnet: NetworkConfig;
  /** "" (env/default), "native", "docker", or "remote". Applied on restart. */
  prover_backend: string;
}

export interface StorageStats {
  records: number;
  bytes: number;
}

export interface ProofSummary {
  job_id: string;
  label?: string;
  network: string;
  created_at_ms: number;
  prove_ms: number;
  status: JobStatus;
  proof_bytes: number;
  error?: string;
}

export interface ProofRecord {
  job_id: string;
  label?: string;
  network: string;
  created_at_ms: number;
  prove_ms: number;
  status: JobStatus;
  payload: unknown;
  proof?: { proof?: string; proof_facts?: string[]; l2_to_l1_messages?: unknown[] };
  error?: string;
}

export const api = {
  status: () => invoke<Status>("status"),
  activity: () => invoke<Activity[]>("activity"),
  testProve: () => invoke<string>("test_prove"),
  getSettings: () => invoke<Settings>("get_settings"),
  setSettings: (settings: Settings) => invoke<void>("set_settings", { settings }),
  storageStats: () => invoke<StorageStats>("storage_stats"),
  clearStorage: () => invoke<number>("clear_storage"),
  listProofs: () => invoke<ProofSummary[]>("list_proofs"),
  proofDetail: (jobId: string) => invoke<ProofRecord | null>("proof_detail", { jobId }),
};
