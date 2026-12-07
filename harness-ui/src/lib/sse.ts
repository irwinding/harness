import type { Agent, AgentStatus } from "@/features/workstreams/api";

export type ApprovalKind = "command" | "file_change" | "permissions";
export type ApprovalDecision = "accept" | "decline";

export interface ThreadItem {
  id: string;
  kind: string;
  text?: string;
  command?: string;
  status?: string;
  output?: string;
}

export interface AgentStatusEventPayload {
  workstream_id: string;
  agent_id: string;
  status: AgentStatus;
}

export interface AgentSpawnedEventPayload {
  workstream_id: string;
  agent: Agent;
}

export interface TurnStartedEventPayload {
  workstream_id: string;
  agent_id: string;
  thread_id: string;
  turn_id: string;
}

export interface MessageDeltaEventPayload {
  workstream_id: string;
  agent_id: string;
  thread_id: string;
  item_id: string;
  delta: string;
}

export interface ItemStartedEventPayload {
  workstream_id: string;
  agent_id: string;
  thread_id: string;
  item: ThreadItem;
}

export interface ItemCompletedEventPayload {
  workstream_id: string;
  agent_id: string;
  thread_id: string;
  item: ThreadItem;
}

export interface TurnCompletedEventPayload {
  workstream_id: string;
  agent_id: string;
  thread_id: string;
  turn_id: string;
}

export interface TurnErrorEventPayload {
  workstream_id: string;
  agent_id: string;
  thread_id: string;
  message: string;
}

export interface ApprovalRequestedEventPayload {
  workstream_id: string;
  agent_id: string;
  thread_id: string;
  request_id: string;
  kind: ApprovalKind;
  title: string;
  detail: string;
}

export interface ApprovalResolvedEventPayload {
  workstream_id: string;
  request_id: string;
  decision: ApprovalDecision;
}

export interface WorkstreamSseEventMap {
  "agent.status": AgentStatusEventPayload;
  "agent.spawned": AgentSpawnedEventPayload;
  "turn.started": TurnStartedEventPayload;
  "message.delta": MessageDeltaEventPayload;
  "item.started": ItemStartedEventPayload;
  "item.completed": ItemCompletedEventPayload;
  "turn.completed": TurnCompletedEventPayload;
  "turn.error": TurnErrorEventPayload;
  "approval.requested": ApprovalRequestedEventPayload;
  "approval.resolved": ApprovalResolvedEventPayload;
}

export type WorkstreamSseEventName = keyof WorkstreamSseEventMap;

export type WorkstreamSseEvent = {
  [K in WorkstreamSseEventName]: {
    type: K;
    data: WorkstreamSseEventMap[K];
  };
}[WorkstreamSseEventName];

const WORKSTREAM_SSE_EVENTS: readonly WorkstreamSseEventName[] = [
  "agent.status",
  "agent.spawned",
  "turn.started",
  "message.delta",
  "item.started",
  "item.completed",
  "turn.completed",
  "turn.error",
  "approval.requested",
  "approval.resolved",
] as const;

export interface WorkstreamSseHandlers {
  onEvent: (event: WorkstreamSseEvent) => void;
  onOpen?: () => void;
  onError?: (event: Event) => void;
}

export function subscribeWorkstreamEvents(
  workstreamId: string,
  handlers: WorkstreamSseHandlers
): () => void {
  const url = `/api/workstreams/${encodeURIComponent(workstreamId)}/events`;
  const source = new EventSource(url);

  const listeners: Array<{
    name: WorkstreamSseEventName;
    fn: EventListener;
  }> = WORKSTREAM_SSE_EVENTS.map((name) => {
    const fn: EventListener = (rawEvent) => {
      const messageEvent = rawEvent as MessageEvent<string>;
      if (typeof messageEvent.data !== "string" || !messageEvent.data) {
        return;
      }
      try {
        const parsed = JSON.parse(
          messageEvent.data
        ) as WorkstreamSseEventMap[typeof name];
        handlers.onEvent({
          type: name,
          data: parsed,
        } as WorkstreamSseEvent);
      } catch {
        // Ignore malformed JSON payloads without tearing down the stream.
      }
    };
    source.addEventListener(name, fn);
    return { name, fn };
  });

  const handleOpen = () => {
    handlers.onOpen?.();
  };

  const handleError = (event: Event) => {
    handlers.onError?.(event);
  };

  source.addEventListener("open", handleOpen);
  source.addEventListener("error", handleError);

  return () => {
    for (const { name, fn } of listeners) {
      source.removeEventListener(name, fn);
    }
    source.removeEventListener("open", handleOpen);
    source.removeEventListener("error", handleError);
    source.close();
  };
}
