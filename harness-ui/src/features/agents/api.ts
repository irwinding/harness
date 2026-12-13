import { queryOptions } from "@tanstack/react-query";

import type { Agent, AgentStatus } from "@/features/workstreams/api";
import { apiFetch } from "@/lib/api";
import type { ApprovalDecision, ThreadItem } from "@/lib/sse";

export interface ThreadTurn {
  id: string;
  status: string;
  items: ThreadItem[];
}

export interface AgentThreadResponse {
  agent_id: string;
  thread_id: string | null;
  turns: ThreadTurn[];
}

export interface ModelOption {
  id: string;
  display_name: string;
  is_default: boolean;
  supported_reasoning_efforts: string[];
}

export type AutonomyLevel =
  | "read_only"
  | "default"
  | "workspace_auto"
  | "full_auto";

export interface StartAgentTurnRequest {
  prompt: string;
  model?: string;
  effort?: string;
  autonomy?: AutonomyLevel;
}

export interface StartAgentTurnResponse {
  agent_id: string;
  thread_id: string;
  turn_id: string;
  status: AgentStatus;
}

export interface InterruptAgentTurnResponse {
  agent_id: string;
  status: AgentStatus;
}

export interface ResolveApprovalRequest {
  decision: ApprovalDecision;
}

export interface ResolveApprovalResponse {
  request_id: string;
  decision: ApprovalDecision;
}

export function modelsQueryKey() {
  return ["models"] as const;
}

export function workstreamAgentsQueryKey(workstreamId: string) {
  return ["workstreams", workstreamId, "agents"] as const;
}

export function agentThreadQueryKey(agentId: string) {
  return ["agents", agentId, "thread"] as const;
}

export function listModels(): Promise<ModelOption[]> {
  return apiFetch<ModelOption[]>("/models");
}

export function listWorkstreamAgents(workstreamId: string): Promise<Agent[]> {
  return apiFetch<Agent[]>(
    `/workstreams/${encodeURIComponent(workstreamId)}/agents`
  );
}

export function getAgentThread(agentId: string): Promise<AgentThreadResponse> {
  return apiFetch<AgentThreadResponse>(
    `/agents/${encodeURIComponent(agentId)}/thread`
  );
}

export function startAgentTurn(
  agentId: string,
  request: StartAgentTurnRequest
): Promise<StartAgentTurnResponse> {
  const payload: StartAgentTurnRequest = {
    prompt: request.prompt,
    ...(request.model ? { model: request.model } : {}),
    ...(request.effort ? { effort: request.effort } : {}),
    ...(request.autonomy ? { autonomy: request.autonomy } : {}),
  };
  return apiFetch<StartAgentTurnResponse>(
    `/agents/${encodeURIComponent(agentId)}/turns`,
    {
      method: "POST",
      body: JSON.stringify(payload),
    }
  );
}

export function interruptAgentTurn(
  agentId: string
): Promise<InterruptAgentTurnResponse> {
  return apiFetch<InterruptAgentTurnResponse>(
    `/agents/${encodeURIComponent(agentId)}/interrupt`,
    {
      method: "POST",
    }
  );
}

export function resolveApproval(
  workstreamId: string,
  requestId: string,
  decision: ApprovalDecision
): Promise<ResolveApprovalResponse> {
  const payload: ResolveApprovalRequest = { decision };
  return apiFetch<ResolveApprovalResponse>(
    `/workstreams/${encodeURIComponent(workstreamId)}/approvals/${encodeURIComponent(requestId)}`,
    {
      method: "POST",
      body: JSON.stringify(payload),
    }
  );
}

export function workstreamAgentsQueryOptions(workstreamId: string) {
  return queryOptions({
    queryKey: workstreamAgentsQueryKey(workstreamId),
    queryFn: () => listWorkstreamAgents(workstreamId),
  });
}

export function modelsQueryOptions() {
  return queryOptions({
    queryKey: modelsQueryKey(),
    queryFn: listModels,
    staleTime: 5 * 60_000,
  });
}

export function agentThreadQueryOptions(agentId: string) {
  return queryOptions({
    queryKey: agentThreadQueryKey(agentId),
    queryFn: () => getAgentThread(agentId),
  });
}
