import { useCallback, useEffect, useReducer, useRef } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";

import {
  agentThreadQueryOptions,
  interruptAgentTurn,
  resolveApproval,
  startAgentTurn,
  workstreamAgentsQueryKey,
  workstreamAgentsQueryOptions,
  type StartAgentTurnRequest,
  type ThreadTurn,
} from "@/features/agents/api";
import type { Agent, AgentStatus } from "@/features/workstreams/api";
import {
  subscribeWorkstreamEvents,
  type ApprovalDecision,
  type ThreadItem,
  type WorkstreamSseEvent,
} from "@/lib/sse";

import type { ApprovalEntry, TimelineTurn } from "./types";

interface ThreadReducerState {
  scopeKey: string;
  hydrated: boolean;
  turns: TimelineTurn[];
}

type ThreadAction =
  | { type: "RESET"; scopeKey: string }
  | { type: "HYDRATE"; scopeKey: string; turns: ThreadTurn[] }
  | {
      type: "OPTIMISTIC_USER_TURN";
      tempTurnId: string;
      prompt: string;
      appendToActive?: boolean;
    }
  | { type: "CONFIRM_USER_TURN"; tempTurnId: string; turnId: string }
  | { type: "ROLLBACK_USER_TURN"; tempTurnId: string }
  | { type: "SSE_EVENT"; event: WorkstreamSseEvent; activeAgentId: string }
  | {
      type: "LOCAL_APPROVAL_RESOLVED";
      requestId: string;
      decision: ApprovalDecision;
    };

function toTimelineTurns(turns: ThreadTurn[]): TimelineTurn[] {
  return turns.map((turn) => ({
    id: turn.id,
    status: turn.status,
    entries: turn.items.map((item) => ({ type: "item", item })),
  }));
}

function ensureActiveTurnIndex(turns: TimelineTurn[]): {
  turns: TimelineTurn[];
  index: number;
} {
  if (turns.length > 0) {
    const lastIdx = turns.length - 1;
    if (turns[lastIdx].status === "running" || turns[lastIdx].status === "in_progress") {
      return { turns, index: lastIdx };
    }
  }
  const nextTurn: TimelineTurn = {
    id: `live-turn-${Date.now()}`,
    status: "running",
    entries: [],
  };
  return { turns: [...turns, nextTurn], index: turns.length };
}

function upsertItemInTurns(
  turns: TimelineTurn[],
  item: ThreadItem,
  mode: "started" | "completed"
): TimelineTurn[] {
  for (let t = turns.length - 1; t >= 0; t -= 1) {
    const turn = turns[t];
    const entryIdx = turn.entries.findIndex(
      (entry) => entry.type === "item" && entry.item.id === item.id
    );
    if (entryIdx !== -1) {
      const existing = turn.entries[entryIdx];
      if (existing.type !== "item") continue;
      const merged: ThreadItem = {
        ...existing.item,
        ...item,
        text:
          item.text !== undefined
            ? item.text
            : existing.item.text,
        status:
          item.status ??
          (mode === "completed" ? "completed" : existing.item.status ?? "in_progress"),
      };
      const nextEntries = [...turn.entries];
      nextEntries[entryIdx] = { type: "item", item: merged };
      const nextTurns = [...turns];
      nextTurns[t] = { ...turn, entries: nextEntries };
      return nextTurns;
    }

    // Deduplicate optimistic user_message when the real server item arrives.
    if (item.kind === "user_message" && item.text !== undefined) {
      const optIdx = turn.entries.findIndex(
        (entry) =>
          entry.type === "item" &&
          entry.item.kind === "user_message" &&
          entry.item.id.startsWith("optimistic-user-") &&
          entry.item.text?.trim() === item.text?.trim()
      );
      if (optIdx !== -1) {
        const nextEntries = [...turn.entries];
        nextEntries[optIdx] = {
          type: "item",
          item: { ...item, status: item.status ?? "completed" },
        };
        const nextTurns = [...turns];
        nextTurns[t] = { ...turn, entries: nextEntries };
        return nextTurns;
      }
    }
  }

  const { turns: baseTurns, index } = ensureActiveTurnIndex(turns);
  const target = baseTurns[index];
  const normalizedItem: ThreadItem = {
    ...item,
    status: item.status ?? (mode === "completed" ? "completed" : "in_progress"),
  };
  const nextTurns = [...baseTurns];
  nextTurns[index] = {
    ...target,
    entries: [...target.entries, { type: "item", item: normalizedItem }],
  };
  return nextTurns;
}

function appendDeltaInTurns(
  turns: TimelineTurn[],
  itemId: string,
  delta: string
): TimelineTurn[] {
  for (let t = turns.length - 1; t >= 0; t -= 1) {
    const turn = turns[t];
    const entryIdx = turn.entries.findIndex(
      (entry) => entry.type === "item" && entry.item.id === itemId
    );
    if (entryIdx !== -1) {
      const existing = turn.entries[entryIdx];
      if (existing.type !== "item") continue;
      const nextEntries = [...turn.entries];
      nextEntries[entryIdx] = {
        type: "item",
        item: {
          ...existing.item,
          text: `${existing.item.text ?? ""}${delta}`,
          status: existing.item.status ?? "in_progress",
        },
      };
      const nextTurns = [...turns];
      nextTurns[t] = { ...turn, entries: nextEntries };
      return nextTurns;
    }
  }

  const { turns: baseTurns, index } = ensureActiveTurnIndex(turns);
  const target = baseTurns[index];
  const nextTurns = [...baseTurns];
  nextTurns[index] = {
    ...target,
    entries: [
      ...target.entries,
      {
        type: "item",
        item: {
          id: itemId,
          kind: "agent_message",
          text: delta,
          status: "in_progress",
        },
      },
    ],
  };
  return nextTurns;
}

function upsertApprovalInTurns(
  turns: TimelineTurn[],
  approval: ApprovalEntry
): TimelineTurn[] {
  for (let t = turns.length - 1; t >= 0; t -= 1) {
    const turn = turns[t];
    const idx = turn.entries.findIndex(
      (entry) =>
        entry.type === "approval" &&
        entry.approval.requestId === approval.requestId
    );
    if (idx !== -1) {
      const nextEntries = [...turn.entries];
      nextEntries[idx] = { type: "approval", approval };
      const nextTurns = [...turns];
      nextTurns[t] = { ...turn, entries: nextEntries };
      return nextTurns;
    }
  }

  const { turns: baseTurns, index } = ensureActiveTurnIndex(turns);
  const target = baseTurns[index];
  const nextTurns = [...baseTurns];
  nextTurns[index] = {
    ...target,
    entries: [...target.entries, { type: "approval", approval }],
  };
  return nextTurns;
}

function resolveApprovalInTurns(
  turns: TimelineTurn[],
  requestId: string,
  decision: ApprovalDecision
): TimelineTurn[] {
  let changed = false;
  const nextTurns = turns.map((turn) => {
    let turnChanged = false;
    const nextEntries = turn.entries.map((entry) => {
      if (
        entry.type === "approval" &&
        entry.approval.requestId === requestId
      ) {
        turnChanged = true;
        changed = true;
        return {
          type: "approval" as const,
          approval: {
            ...entry.approval,
            status: "resolved" as const,
            decision,
          },
        };
      }
      return entry;
    });
    return turnChanged ? { ...turn, entries: nextEntries } : turn;
  });
  return changed ? nextTurns : turns;
}

function threadReducer(
  state: ThreadReducerState,
  action: ThreadAction
): ThreadReducerState {
  switch (action.type) {
    case "RESET":
      return {
        scopeKey: action.scopeKey,
        hydrated: false,
        turns: [],
      };

    case "HYDRATE": {
      if (action.scopeKey !== state.scopeKey) {
        return {
          scopeKey: action.scopeKey,
          hydrated: true,
          turns: toTimelineTurns(action.turns),
        };
      }
      if (state.hydrated) {
        return state;
      }
      const hydratedTurns = toTimelineTurns(action.turns);
      if (state.turns.length === 0) {
        return { ...state, hydrated: true, turns: hydratedTurns };
      }
      // Preserve any live turns received before initial hydration completed.
      const hydratedIds = new Set(hydratedTurns.map((t) => t.id));
      const extraLiveTurns = state.turns.filter((t) => !hydratedIds.has(t.id));
      return {
        ...state,
        hydrated: true,
        turns: [...hydratedTurns, ...extraLiveTurns],
      };
    }

    case "OPTIMISTIC_USER_TURN": {
      const optimisticEntry = {
        type: "item" as const,
        item: {
          id: `optimistic-user-${action.tempTurnId}`,
          kind: "user_message",
          text: action.prompt,
          status: "completed",
        },
      };
      if (action.appendToActive && state.turns.length > 0) {
        const lastIdx = state.turns.length - 1;
        const lastTurn = state.turns[lastIdx];
        if (lastTurn.status === "running" || lastTurn.status === "in_progress") {
          const nextTurns = [...state.turns];
          nextTurns[lastIdx] = {
            ...lastTurn,
            entries: [...lastTurn.entries, optimisticEntry],
          };
          return { ...state, turns: nextTurns };
        }
      }
      const nextTurn: TimelineTurn = {
        id: action.tempTurnId,
        status: "running",
        entries: [optimisticEntry],
      };
      return {
        ...state,
        turns: [...state.turns, nextTurn],
      };
    }

    case "CONFIRM_USER_TURN": {
      const existingRealIdx = state.turns.findIndex(
        (t) => t.id === action.turnId
      );
      const tempIdx = state.turns.findIndex((t) => t.id === action.tempTurnId);

      if (tempIdx === -1) {
        // Check if the optimistic user message was appended to an active turn (steering).
        const optItemId = `optimistic-user-${action.tempTurnId}`;
        const hostIdx = state.turns.findIndex((t) =>
          t.entries.some((e) => e.type === "item" && e.item.id === optItemId)
        );
        if (hostIdx === -1 || state.turns[hostIdx].id === action.turnId) {
          return state;
        }
        // Backend fell back to a new turn instead of steering the old one: move optimistic entry.
        const hostTurn = state.turns[hostIdx];
        const optEntry = hostTurn.entries.find(
          (e) => e.type === "item" && e.item.id === optItemId
        );
        const cleanedHost = {
          ...hostTurn,
          entries: hostTurn.entries.filter(
            (e) => !(e.type === "item" && e.item.id === optItemId)
          ),
        };
        const nextTurns = state.turns.map((t, idx) =>
          idx === hostIdx ? cleanedHost : t
        );
        if (!optEntry) return { ...state, turns: nextTurns };
        if (existingRealIdx !== -1) {
          const realTurn = nextTurns[existingRealIdx];
          const alreadyHas = realTurn.entries.some(
            (e) =>
              e.type === "item" &&
              e.item.kind === "user_message" &&
              optEntry.type === "item" &&
              e.item.text?.trim() === optEntry.item.text?.trim()
          );
          if (!alreadyHas) {
            nextTurns[existingRealIdx] = {
              ...realTurn,
              entries: [optEntry, ...realTurn.entries],
            };
          }
          return { ...state, turns: nextTurns };
        }
        return {
          ...state,
          turns: [
            ...nextTurns,
            { id: action.turnId, status: "running", entries: [optEntry] },
          ],
        };
      }

      if (existingRealIdx !== -1 && existingRealIdx !== tempIdx) {
        // SSE turn.started arrived before POST resolved — merge non-duplicate entries.
        const tempTurn = state.turns[tempIdx];
        const realTurn = state.turns[existingRealIdx];
        const hasUserMsg = realTurn.entries.some(
          (e) => e.type === "item" && e.item.kind === "user_message"
        );
        const mergedEntries = hasUserMsg
          ? realTurn.entries
          : [...tempTurn.entries, ...realTurn.entries];
        const nextTurns = state.turns
          .filter((_, idx) => idx !== tempIdx)
          .map((t) =>
            t.id === action.turnId ? { ...t, entries: mergedEntries } : t
          );
        return { ...state, turns: nextTurns };
      }

      const nextTurns = [...state.turns];
      nextTurns[tempIdx] = {
        ...nextTurns[tempIdx],
        id: action.turnId,
      };
      return { ...state, turns: nextTurns };
    }

    case "ROLLBACK_USER_TURN": {
      const optItemId = `optimistic-user-${action.tempTurnId}`;
      return {
        ...state,
        turns: state.turns
          .filter((t) => t.id !== action.tempTurnId)
          .map((t) => ({
            ...t,
            entries: t.entries.filter(
              (e) => !(e.type === "item" && e.item.id === optItemId)
            ),
          })),
      };
    }

    case "LOCAL_APPROVAL_RESOLVED":
      return {
        ...state,
        turns: resolveApprovalInTurns(
          state.turns,
          action.requestId,
          action.decision
        ),
      };

    case "SSE_EVENT": {
      const { event, activeAgentId } = action;
      switch (event.type) {
        case "turn.started": {
          if (event.data.agent_id !== activeAgentId) return state;
          const existingIdx = state.turns.findIndex(
            (t) => t.id === event.data.turn_id
          );
          if (existingIdx !== -1) {
            const nextTurns = [...state.turns];
            nextTurns[existingIdx] = {
              ...nextTurns[existingIdx],
              status: "running",
              errorMessage: undefined,
            };
            return { ...state, turns: nextTurns };
          }
          // Adopt an optimistic or live placeholder turn if one is currently at the tail.
          const lastIdx = state.turns.length - 1;
          if (
            lastIdx >= 0 &&
            (state.turns[lastIdx].id.startsWith("optimistic-turn-") ||
              state.turns[lastIdx].id.startsWith("live-turn-"))
          ) {
            const nextTurns = [...state.turns];
            nextTurns[lastIdx] = {
              ...nextTurns[lastIdx],
              id: event.data.turn_id,
              status: "running",
              errorMessage: undefined,
            };
            return { ...state, turns: nextTurns };
          }
          return {
            ...state,
            turns: [
              ...state.turns,
              { id: event.data.turn_id, status: "running", entries: [] },
            ],
          };
        }

        case "item.started": {
          if (event.data.agent_id !== activeAgentId) return state;
          return {
            ...state,
            turns: upsertItemInTurns(state.turns, event.data.item, "started"),
          };
        }

        case "message.delta": {
          if (event.data.agent_id !== activeAgentId) return state;
          return {
            ...state,
            turns: appendDeltaInTurns(
              state.turns,
              event.data.item_id,
              event.data.delta
            ),
          };
        }

        case "item.completed": {
          if (event.data.agent_id !== activeAgentId) return state;
          return {
            ...state,
            turns: upsertItemInTurns(state.turns, event.data.item, "completed"),
          };
        }

        case "turn.completed": {
          if (event.data.agent_id !== activeAgentId) return state;
          const idx = state.turns.findIndex(
            (t) => t.id === event.data.turn_id
          );
          const targetIdx = idx !== -1 ? idx : state.turns.length - 1;
          if (targetIdx < 0) return state;
          const target = state.turns[targetIdx];
          const finalizedEntries = target.entries.map((entry) => {
            if (entry.type === "item" && entry.item.status === "in_progress") {
              return {
                type: "item" as const,
                item: { ...entry.item, status: "completed" },
              };
            }
            return entry;
          });
          const nextTurns = [...state.turns];
          nextTurns[targetIdx] = {
            ...target,
            status: "completed",
            entries: finalizedEntries,
          };
          return { ...state, turns: nextTurns };
        }

        case "turn.error": {
          if (event.data.agent_id !== activeAgentId) return state;
          const { turns: baseTurns, index } = ensureActiveTurnIndex(
            state.turns
          );
          const target = baseTurns[index];
          const nextTurns = [...baseTurns];
          nextTurns[index] = {
            ...target,
            status: "error",
            errorMessage: event.data.message,
          };
          return { ...state, turns: nextTurns };
        }

        case "approval.requested": {
          if (event.data.agent_id !== activeAgentId) return state;
          const approval: ApprovalEntry = {
            requestId: event.data.request_id,
            agentId: event.data.agent_id,
            threadId: event.data.thread_id,
            kind: event.data.kind,
            title: event.data.title,
            detail: event.data.detail,
            status: "pending",
          };
          return {
            ...state,
            turns: upsertApprovalInTurns(state.turns, approval),
          };
        }

        case "approval.resolved": {
          return {
            ...state,
            turns: resolveApprovalInTurns(
              state.turns,
              event.data.request_id,
              event.data.decision
            ),
          };
        }

        default:
          return state;
      }
    }
  }
}

export function useWorkstreamThread(
  workstreamId: string,
  selectedAgentId?: string | null
) {
  const queryClient = useQueryClient();

  const agentsQuery = useQuery(workstreamAgentsQueryOptions(workstreamId));

  const agents = agentsQuery.data ?? [];
  const orchestrator =
    agents.find((a) => a.role_name === "orchestrator") ?? agents[0] ?? null;
  const workers = agents.filter((a) => a.role_name === "worker");
  const activeAgent =
    (selectedAgentId ? agents.find((a) => a.id === selectedAgentId) : null) ??
    orchestrator;

  const activeAgentId = activeAgent?.id ?? "";
  const scopeKey = `${workstreamId}:${activeAgentId}`;

  const threadQuery = useQuery({
    ...agentThreadQueryOptions(activeAgentId),
    enabled: Boolean(activeAgentId),
  });

  const [state, dispatch] = useReducer(threadReducer, {
    scopeKey,
    hydrated: false,
    turns: [],
  });

  const activeAgentIdRef = useRef(activeAgentId);
  activeAgentIdRef.current = activeAgentId;

  // Reset timeline when switching workstreams or active agents.
  useEffect(() => {
    dispatch({ type: "RESET", scopeKey });
  }, [scopeKey]);

  // Hydrate initial history from GET /api/agents/{id}/thread.
  useEffect(() => {
    if (activeAgentId && threadQuery.data) {
      dispatch({
        type: "HYDRATE",
        scopeKey,
        turns: threadQuery.data.turns,
      });
    }
  }, [activeAgentId, scopeKey, threadQuery.data]);

  const updateCachedAgentStatus = useCallback(
    (agentId: string, status: AgentStatus) => {
      queryClient.setQueryData<Agent[]>(
        workstreamAgentsQueryKey(workstreamId),
        (prev) =>
          prev?.map((agent) =>
            agent.id === agentId ? { ...agent, status } : agent
          )
      );
    },
    [queryClient, workstreamId]
  );

  // Subscribe to live workstream SSE events.
  useEffect(() => {
    const unsubscribe = subscribeWorkstreamEvents(workstreamId, {
      onEvent: (event) => {
        if (event.type === "agent.status") {
          updateCachedAgentStatus(event.data.agent_id, event.data.status);
          return;
        }
        if (event.type === "agent.spawned") {
          queryClient.setQueryData<Agent[]>(
            workstreamAgentsQueryKey(workstreamId),
            (prev) => {
              if (!prev) return [event.data.agent];
              if (prev.some((a) => a.id === event.data.agent.id)) {
                return prev;
              }
              return [...prev, event.data.agent];
            }
          );
          return;
        }

        if (event.type === "turn.started") {
          updateCachedAgentStatus(event.data.agent_id, "running");
        } else if (event.type === "turn.completed") {
          updateCachedAgentStatus(event.data.agent_id, "idle");
        } else if (event.type === "turn.error") {
          updateCachedAgentStatus(event.data.agent_id, "error");
        }

        const currentAgentId = activeAgentIdRef.current;
        if (!currentAgentId) return;

        dispatch({
          type: "SSE_EVENT",
          event,
          activeAgentId: currentAgentId,
        });
      },
    });

    return unsubscribe;
  }, [workstreamId, queryClient, updateCachedAgentStatus]);

  const sendTurnMutation = useMutation({
    mutationFn: async (request: StartAgentTurnRequest) => {
      if (!activeAgentId) {
        throw new Error("No agent is available for this workstream.");
      }
      return startAgentTurn(activeAgentId, request);
    },
    onMutate: (request) => {
      const tempTurnId = `optimistic-turn-${Date.now()}`;
      dispatch({
        type: "OPTIMISTIC_USER_TURN",
        tempTurnId,
        prompt: request.prompt,
        appendToActive: activeAgent?.status === "running",
      });
      if (activeAgentId) {
        updateCachedAgentStatus(activeAgentId, "running");
      }
      return { tempTurnId };
    },
    onSuccess: (response, _prompt, context) => {
      if (context?.tempTurnId) {
        dispatch({
          type: "CONFIRM_USER_TURN",
          tempTurnId: context.tempTurnId,
          turnId: response.turn_id,
        });
      }
      updateCachedAgentStatus(response.agent_id, response.status);
    },
    onError: (_error, _prompt, context) => {
      if (context?.tempTurnId) {
        dispatch({ type: "ROLLBACK_USER_TURN", tempTurnId: context.tempTurnId });
      }
      if (activeAgentId) {
        void queryClient.invalidateQueries({
          queryKey: workstreamAgentsQueryKey(workstreamId),
        });
      }
    },
  });

  const interruptTurnMutation = useMutation({
    mutationFn: async () => {
      if (!activeAgentId) {
        throw new Error("No agent is available for this workstream.");
      }
      return interruptAgentTurn(activeAgentId);
    },
    onSuccess: (response) => {
      if (response.status !== "running") {
        updateCachedAgentStatus(response.agent_id, response.status);
      }
    },
  });

  const decideApproval = useCallback(
    async (requestId: string, decision: ApprovalDecision) => {
      await resolveApproval(workstreamId, requestId, decision);
      dispatch({ type: "LOCAL_APPROVAL_RESOLVED", requestId, decision });
    },
    [workstreamId]
  );

  const isSubmitting = sendTurnMutation.isPending;
  const isRunning = activeAgent?.status === "running" || isSubmitting;

  return {
    agents,
    workers,
    orchestrator,
    activeAgent,
    turns: state.turns,
    isLoadingAgents: agentsQuery.isPending,
    agentsError: agentsQuery.error,
    refetchAgents: agentsQuery.refetch,
    isLoadingThread: Boolean(activeAgentId) && threadQuery.isPending,
    threadError: threadQuery.error,
    refetchThread: threadQuery.refetch,
    isRunning,
    isSubmitting,
    sendPrompt: sendTurnMutation.mutateAsync,
    sendError: sendTurnMutation.error,
    clearSendError: sendTurnMutation.reset,
    isInterrupting: interruptTurnMutation.isPending,
    stopTurn: interruptTurnMutation.mutateAsync,
    decideApproval,
  };
}
