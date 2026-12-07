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

export interface StartAgentTurnRequest {
  prompt: string;
}

export interface StartAgentTurnResponse {
  agent_id: string;
  thread_id: string;
  turn_id: string;
  status: AgentStatus;
}

export interface ResolveApprovalRequest {
  decision: ApprovalDecision;
}

export interface ResolveApprovalResponse {
  request_id: string;
  decision: ApprovalDecision;
}

export function workstreamAgentsQueryKey(workstreamId: string) {
  return ["workstreams", workstreamId, "agents"] as const;
}

export function agentThreadQueryKey(agentId: string) {
  return ["agents", agentId, "thread"] as const;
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
  prompt: string
): Promise<StartAgentTurnResponse> {
  const payload: StartAgentTurnRequest = { prompt };
  return apiFetch<StartAgentTurnResponse>(
    `/agents/${encodeURIComponent(agentId)}/turns`,
    {
      method: "POST",
      body: JSON.stringify(payload),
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

export function agentThreadQueryOptions(agentId: string) {
  return queryOptions({
    queryKey: agentThreadQueryKey(agentId),
    queryFn: () => getAgentThread(agentId),
  });
}
