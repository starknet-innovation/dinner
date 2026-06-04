// Thin wrappers over the Tauri IPC commands exposed by src-tauri/src/lib.rs.
// The companion's own UI talks to the core over IPC; external web apps use the
// HTTP server (http://127.0.0.1:9909) instead.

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
  label?: string;
}

export const api = {
  status: () => invoke<Status>("status"),
  activity: () => invoke<Activity[]>("activity"),
  testProve: () => invoke<string>("test_prove"),
};
