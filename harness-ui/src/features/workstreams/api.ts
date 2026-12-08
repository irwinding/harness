import { queryOptions } from "@tanstack/react-query";

import { apiFetch } from "@/lib/api";

export type WorkstreamStatus = "active" | "archived";

export interface Workstream {
  id: string;
  name: string;
  workspace_path: string;
  repo_path: string | null;
  status: WorkstreamStatus;
  created_at: string;
  updated_at: string;
}

export type AgentStatus = "idle" | "running" | "done" | "error";

export interface Agent {
  id: string;
  workstream_id: string;
  parent_agent_id: string | null;
  name: string;
  role_name: string;
  thread_id: string | null;
  status: AgentStatus;
  created_at: string;
  updated_at: string;
}

export interface CreateWorkstreamRequest {
  name: string;
  repo_path?: string;
}

export interface PickDirectoryResponse {
  path: string | null;
}

export interface CreateWorkstreamResponse {
  workstream: Workstream;
  orchestrator: Agent;
}

export interface UpdateWorkstreamRequest {
  name?: string;
  status?: WorkstreamStatus;
}

export const workstreamsQueryKey = ["workstreams"] as const;

export function listWorkstreams(): Promise<Workstream[]> {
  return apiFetch<Workstream[]>("/workstreams");
}

export function createWorkstream(
  input: CreateWorkstreamRequest
): Promise<CreateWorkstreamResponse> {
  return apiFetch<CreateWorkstreamResponse>("/workstreams", {
    method: "POST",
    body: JSON.stringify(input),
  });
}

export function pickDirectory(): Promise<PickDirectoryResponse> {
  return apiFetch<PickDirectoryResponse>("/fs/pick-directory", {
    method: "POST",
  });
}

export function updateWorkstream(
  id: string,
  input: UpdateWorkstreamRequest
): Promise<Workstream> {
  return apiFetch<Workstream>(`/workstreams/${encodeURIComponent(id)}`, {
    method: "PATCH",
    body: JSON.stringify(input),
  });
}

export function workstreamsQueryOptions() {
  return queryOptions({
    queryKey: workstreamsQueryKey,
    queryFn: listWorkstreams,
  });
}
