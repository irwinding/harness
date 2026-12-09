import { useCallback, useEffect, useRef, useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { createFileRoute } from "@tanstack/react-router";
import { AlertCircle, ArrowDown, MessageSquare, RefreshCw } from "lucide-react";

import { Button } from "@/components/ui/button";
import {
  ActivityGroup,
  groupTurnEntries,
} from "@/features/thread/activity-group";
import { ApprovalRequestCard } from "@/features/thread/approval-request-card";
import { MessageContent } from "@/features/thread/message-content";
import { PromptComposer } from "@/features/thread/prompt-composer";
import { useWorkstreamThread } from "@/features/thread/use-workstream-thread";
import { workstreamsQueryOptions } from "@/features/workstreams/api";

const PIN_THRESHOLD_PX = 80;

function isNearBottom(): boolean {
  const doc = document.documentElement;
  const distanceFromBottom =
    doc.scrollHeight - window.scrollY - window.innerHeight;
  return distanceFromBottom <= PIN_THRESHOLD_PX;
}

export const Route = createFileRoute("/workstreams/$workstreamId")({
  component: WorkstreamThreadPage,
});

function WorkstreamThreadPage() {
  const { workstreamId } = Route.useParams();

  const workstreamsQuery = useQuery(workstreamsQueryOptions());
  const workstream = workstreamsQuery.data?.find((w) => w.id === workstreamId);

  const {
    orchestrator,
    turns,
    isLoadingAgents,
    agentsError,
    refetchAgents,
    isLoadingThread,
    threadError,
    refetchThread,
    isRunning,
    isSubmitting,
    sendPrompt,
    sendError,
    clearSendError,
    decideApproval,
  } = useWorkstreamThread(workstreamId);

  const isPinnedRef = useRef(true);
  const [isPinnedToBottom, setIsPinnedToBottom] = useState(true);

  const updatePinnedState = useCallback(() => {
    const pinned = isNearBottom();
    isPinnedRef.current = pinned;
    setIsPinnedToBottom((prev) => (prev === pinned ? prev : pinned));
  }, []);

  useEffect(() => {
    isPinnedRef.current = true;
    setIsPinnedToBottom(true);
  }, [workstreamId]);

  useEffect(() => {
    window.addEventListener("scroll", updatePinnedState, { passive: true });
    window.addEventListener("resize", updatePinnedState, { passive: true });
    return () => {
      window.removeEventListener("scroll", updatePinnedState);
      window.removeEventListener("resize", updatePinnedState);
    };
  }, [updatePinnedState]);

  const scrollSignature = turns
    .map((t) => {
      const last = t.entries[t.entries.length - 1];
      const tailLen =
        last?.type === "item"
          ? (last.item.text?.length ?? 0) + (last.item.output?.length ?? 0)
          : last?.approval.status.length ?? 0;
      return `${t.id}:${t.entries.length}:${tailLen}:${t.status}`;
    })
    .join("|");

  useEffect(() => {
    if (!isPinnedRef.current) return;
    window.scrollTo({
      top: document.documentElement.scrollHeight,
      behavior: "instant" as ScrollBehavior,
    });
  }, [scrollSignature]);

  const handleScrollToBottom = useCallback(() => {
    isPinnedRef.current = true;
    setIsPinnedToBottom(true);
    window.scrollTo({
      top: document.documentElement.scrollHeight,
      behavior: "smooth",
    });
  }, []);

  const isInitialLoading = isLoadingAgents || isLoadingThread;
  const loadError = agentsError ?? threadError;

  return (
    <div className="-mt-8 flex min-h-[calc(100vh-2rem)] flex-col">
      <header className="sticky top-0 z-20 -mx-8 mb-6 flex items-center justify-between gap-3 border-b border-border bg-background/95 px-8 pt-4 pb-3 backdrop-blur-xs">
        <div className="flex min-w-0 items-center gap-2.5">
          {workstream ? (
            <h1 className="truncate text-base font-semibold tracking-tight text-foreground">
              {workstream.name}
            </h1>
          ) : workstreamsQuery.isPending ? (
            <div className="h-5 w-40 animate-pulse rounded bg-muted" />
          ) : (
            <h1 className="truncate text-base font-semibold tracking-tight text-foreground">
              Workstream
            </h1>
          )}

          {isRunning && (
            <span
              data-slot="running-indicator"
              className="inline-flex items-center gap-1.5 text-xs font-medium text-[var(--status-amber-fg)]"
            >
              <span className="relative flex size-2" aria-hidden="true">
                <span className="absolute inline-flex h-full w-full animate-ping rounded-full bg-[var(--status-amber-dot)] opacity-75" />
                <span className="relative inline-flex size-2 rounded-full bg-[var(--status-amber-dot)]" />
              </span>
              Running
            </span>
          )}
        </div>
      </header>

      <div className="flex flex-1 flex-col">
        {isInitialLoading ? (
          <div
            className="flex flex-1 flex-col gap-4 py-4"
            aria-label="Loading thread"
            aria-busy="true"
          >
            <div className="ml-auto h-10 w-2/5 animate-pulse rounded-lg bg-muted" />
            <div className="h-20 w-4/5 animate-pulse rounded-lg bg-muted/70" />
            <div className="h-10 w-3/5 animate-pulse rounded-md bg-muted/60" />
          </div>
        ) : loadError ? (
          <div className="flex flex-1 items-center justify-center py-12">
            <div className="flex max-w-md flex-col items-center gap-3 rounded-lg border border-[var(--status-crimson-border)] bg-[var(--status-crimson-bg)] p-5 text-center">
              <AlertCircle className="size-5 text-[var(--status-crimson-fg)]" />
              <p className="text-sm font-medium text-[var(--status-crimson-fg)]">
                {loadError instanceof Error
                  ? loadError.message
                  : "Failed to load workstream thread."}
              </p>
              <Button
                type="button"
                size="sm"
                variant="outline"
                onClick={() => {
                  void refetchAgents();
                  void refetchThread();
                }}
              >
                <RefreshCw className="size-3.5" />
                Retry
              </Button>
            </div>
          </div>
        ) : turns.length === 0 ? (
          <div className="flex flex-1 flex-col items-center justify-center gap-2.5 py-16 text-center">
            <div className="flex size-10 items-center justify-center rounded-full border border-border bg-card text-muted-foreground">
              <MessageSquare className="size-4" />
            </div>
            <p className="text-sm font-medium text-foreground">
              Start a conversation in this workstream
            </p>
            <p className="max-w-sm text-xs text-muted-foreground">
              Send a prompt below to run the orchestrator in this workspace.
            </p>
          </div>
        ) : (
          <div className="flex flex-1 flex-col gap-6 pb-6">
            {turns.map((turn) => {
              const blocks = groupTurnEntries(turn.entries);
              return (
                <section
                  key={turn.id}
                  data-turn-id={turn.id}
                  className="flex flex-col gap-3"
                >
                  {blocks.map((block) => {
                    if (block.type === "approval") {
                      return (
                        <ApprovalRequestCard
                          key={`approval-${block.approval.requestId}`}
                          approval={block.approval}
                          onDecide={decideApproval}
                        />
                      );
                    }

                    if (block.type === "activity") {
                      return (
                        <ActivityGroup key={block.key} items={block.items} />
                      );
                    }

                    const { item } = block;

                    if (item.kind === "user_message") {
                      return (
                        <div key={item.id} className="flex justify-end">
                          <div className="max-w-[85%] rounded-lg border border-border bg-muted/75 px-4 py-2.5 text-sm leading-relaxed text-foreground whitespace-pre-wrap break-words">
                            {item.text ?? ""}
                          </div>
                        </div>
                      );
                    }

                    const isStreaming =
                      turn.status === "running" &&
                      item.status !== "completed";
                    return (
                      <div key={item.id} className="max-w-full py-0.5">
                        <MessageContent
                          text={item.text ?? ""}
                          isStreaming={isStreaming}
                        />
                      </div>
                    );
                  })}

                  {turn.errorMessage && (
                    <div
                      role="alert"
                      className="flex items-start gap-2 rounded-md border border-[var(--status-crimson-border)] bg-[var(--status-crimson-bg)] px-3.5 py-2.5 text-xs text-[var(--status-crimson-fg)]"
                    >
                      <AlertCircle className="mt-0.5 size-3.5 shrink-0" />
                      <span className="whitespace-pre-wrap break-words">
                        {turn.errorMessage}
                      </span>
                    </div>
                  )}
                </section>
              );
            })}
          </div>
        )}
      </div>

      <div className="sticky bottom-0 z-10">
        {!isPinnedToBottom && turns.length > 0 && (
          <div className="pointer-events-none absolute -top-12 inset-x-0 flex justify-center">
            <button
              type="button"
              onClick={handleScrollToBottom}
              aria-label="Scroll to latest"
              className="pointer-events-auto inline-flex size-8 items-center justify-center rounded-full border border-border bg-card text-foreground shadow-md transition-colors hover:bg-accent focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring cursor-pointer"
            >
              <ArrowDown className="size-4" />
            </button>
          </div>
        )}

        <PromptComposer
          disabled={!orchestrator || Boolean(loadError)}
          isRunning={isRunning}
          isSubmitting={isSubmitting}
          repoPath={workstream?.repo_path ?? null}
          error={
            sendError instanceof Error
              ? sendError.message
              : sendError
                ? "Failed to send prompt."
                : null
          }
          onClearError={clearSendError}
          onSubmit={async (request) => {
            await sendPrompt(request);
          }}
        />
      </div>
    </div>
  );
}
