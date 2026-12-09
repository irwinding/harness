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
  repo_path: string;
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

export type FileRoot = "shared" | "repo";
export type FileEntryKind = "dir" | "file";

export interface FileEntry {
  name: string;
  path: string;
  kind: FileEntryKind;
  size: number | null;
}

export interface ListFilesResponse {
  root: FileRoot;
  base_path: string;
  path: string;
  entries: FileEntry[];
}

export interface FileContentResponse {
  root: FileRoot;
  path: string;
  abs_path: string;
  size: number;
  truncated: boolean;
  is_binary: boolean;
  content: string | null;
}

export interface OpenInIdeRequest {
  abs_path: string;
  line?: number;
}

export interface OpenInIdeResponse {
  opened: boolean;
}

export type FileContentQueryTarget =
  | { kind: "shared"; path: string }
  | { kind: "abs"; absPath: string };

export function workstreamFilesQueryKey(workstreamId: string, path = "") {
  return ["workstreams", workstreamId, "files", path] as const;
}

export function workstreamFileContentQueryKey(
  workstreamId: string,
  target: FileContentQueryTarget
) {
  return [
    "workstreams",
    workstreamId,
    "file-content",
    target.kind,
    target.kind === "shared" ? target.path : target.absPath,
  ] as const;
}

export function listWorkstreamFiles(
  workstreamId: string,
  path = ""
): Promise<ListFilesResponse> {
  const qs = path ? `?path=${encodeURIComponent(path)}` : "";
  return apiFetch<ListFilesResponse>(
    `/workstreams/${encodeURIComponent(workstreamId)}/files${qs}`
  );
}

export function getWorkstreamFileContent(
  workstreamId: string,
  target: FileContentQueryTarget
): Promise<FileContentResponse> {
  const qs =
    target.kind === "shared"
      ? `?path=${encodeURIComponent(target.path)}`
      : `?abs_path=${encodeURIComponent(target.absPath)}`;
  return apiFetch<FileContentResponse>(
    `/workstreams/${encodeURIComponent(workstreamId)}/files/content${qs}`
  );
}

export function openWorkstreamFileInIde(
  workstreamId: string,
  input: OpenInIdeRequest
): Promise<OpenInIdeResponse> {
  return apiFetch<OpenInIdeResponse>(
    `/workstreams/${encodeURIComponent(workstreamId)}/files/open-in-ide`,
    {
      method: "POST",
      body: JSON.stringify(input),
    }
  );
}

export function workstreamFilesQueryOptions(workstreamId: string, path = "") {
  return queryOptions({
    queryKey: workstreamFilesQueryKey(workstreamId, path),
    queryFn: () => listWorkstreamFiles(workstreamId, path),
  });
}

export function workstreamFileContentQueryOptions(
  workstreamId: string,
  target: FileContentQueryTarget
) {
  return queryOptions({
    queryKey: workstreamFileContentQueryKey(workstreamId, target),
    queryFn: () => getWorkstreamFileContent(workstreamId, target),
    retry: false,
  });
}
