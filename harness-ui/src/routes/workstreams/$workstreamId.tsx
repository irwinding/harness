import { useCallback, useEffect, useRef, useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { createFileRoute } from "@tanstack/react-router";
import {
  AlertCircle,
  ArrowDown,
  ChevronRight,
  MessageSquare,
  PanelLeft,
  PanelRight,
  RefreshCw,
} from "lucide-react";

import { useLeftSidebar } from "@/components/app-shell";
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
import {
  type FilePreviewTarget,
  type RightSidebarTab,
  WorkstreamRightSidebar,
} from "@/features/workstreams/workstream-right-sidebar";
import { cn } from "@/lib/utils";

const PIN_THRESHOLD_PX = 80;
const RIGHT_SIDEBAR_STORAGE_KEY = "harness:workstream-right-sidebar-open";

function readInitialSidebarOpen(): boolean {
  if (typeof window === "undefined") return true;
  try {
    const raw = window.localStorage.getItem(RIGHT_SIDEBAR_STORAGE_KEY);
    if (raw === null) return true;
    return raw === "true";
  } catch {
    return true;
  }
}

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
  const { open: leftSidebarOpen, toggle: toggleLeftSidebar } = useLeftSidebar();

  const [sidebarOpen, setSidebarOpen] = useState<boolean>(
    readInitialSidebarOpen
  );
  const [sidebarTab, setSidebarTab] = useState<RightSidebarTab>("files");
  const [previewTarget, setPreviewTarget] = useState<FilePreviewTarget | null>(
    null
  );
  const [selectedAgentId, setSelectedAgentId] = useState<string | null>(null);

  const workstreamsQuery = useQuery(workstreamsQueryOptions());
  const workstream = workstreamsQuery.data?.find((w) => w.id === workstreamId);

  const {
    workers,
    activeAgent,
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
    isInterrupting,
    stopTurn,
    decideApproval,
  } = useWorkstreamThread(workstreamId, selectedAgentId);

  const isViewingWorker = activeAgent?.role_name === "worker";

  useEffect(() => {
    setSelectedAgentId(null);
    setPreviewTarget(null);
  }, [workstreamId]);

  const handleToggleSidebar = useCallback(() => {
    setSidebarOpen((prev) => {
      const next = !prev;
      try {
        window.localStorage.setItem(RIGHT_SIDEBAR_STORAGE_KEY, String(next));
      } catch {
        // Ignore storage write errors.
      }
      return next;
    });
  }, []);

  const handleOpenFile = useCallback((path: string, line?: number) => {
    setSidebarOpen(true);
    try {
      window.localStorage.setItem(RIGHT_SIDEBAR_STORAGE_KEY, "true");
    } catch {
      // Ignore storage write errors.
    }
    setSidebarTab("files");
    setPreviewTarget({
      kind: path.startsWith("/") ? "abs" : "shared",
      path,
      line,
    });
  }, []);

  const handlePreviewUnavailable = useCallback((path: string) => {
    void navigator.clipboard?.writeText(path);
    setPreviewTarget(null);
  }, []);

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
  }, [workstreamId, activeAgent?.id]);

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
  const workstreamTitle = workstream?.name ?? "Workstream";

  return (
    <div className="flex min-h-screen w-full min-w-0">
      <div className="flex min-h-screen min-w-0 flex-1 flex-col">
        <header className="sticky top-0 z-20 flex h-12 shrink-0 items-center justify-between gap-3 border-b border-border bg-background/95 px-6 backdrop-blur-xs">
          <div className="flex min-w-0 items-center gap-2">
            {!leftSidebarOpen && (
              <button
                type="button"
                onClick={toggleLeftSidebar}
                aria-label="Expand sidebar"
                title="Expand sidebar"
                className="inline-flex size-7 shrink-0 items-center justify-center rounded-md text-muted-foreground transition-colors hover:bg-muted/70 hover:text-foreground focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring cursor-pointer"
              >
                <PanelLeft className="size-4" />
              </button>
            )}
            {workstreamsQuery.isPending && !workstream ? (
              <div className="h-5 w-40 animate-pulse rounded bg-muted" />
            ) : isViewingWorker && activeAgent ? (
              <nav
                aria-label="Agent breadcrumb"
                className="flex min-w-0 items-center gap-1.5"
              >
                <button
                  type="button"
                  onClick={() => setSelectedAgentId(null)}
                  className="truncate text-base font-medium tracking-tight text-muted-foreground transition-colors hover:text-foreground focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring cursor-pointer"
                >
                  {workstreamTitle}
                </button>
                <ChevronRight
                  className="size-4 shrink-0 text-muted-foreground"
                  aria-hidden="true"
                />
                <h1 className="truncate text-base font-semibold tracking-tight text-foreground">
                  {activeAgent.name}
                </h1>
              </nav>
            ) : (
              <h1 className="truncate text-base font-semibold tracking-tight text-foreground">
                {workstreamTitle}
              </h1>
            )}

            {isRunning && (
              <span
                data-slot="running-indicator"
                className="inline-flex shrink-0 items-center gap-1.5 text-xs font-medium text-[var(--status-amber-fg)]"
              >
                <span className="relative flex size-2" aria-hidden="true">
                  <span className="absolute inline-flex h-full w-full animate-ping rounded-full bg-[var(--status-amber-dot)] opacity-75" />
                  <span className="relative inline-flex size-2 rounded-full bg-[var(--status-amber-dot)]" />
                </span>
                Running
              </span>
            )}
          </div>

          <button
            type="button"
            onClick={handleToggleSidebar}
            aria-label="Toggle right sidebar"
            aria-pressed={sidebarOpen}
            title={sidebarOpen ? "Hide sidebar" : "Show sidebar"}
            className={cn(
              "inline-flex size-7 shrink-0 items-center justify-center rounded-md transition-colors focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring cursor-pointer",
              sidebarOpen
                ? "bg-muted text-foreground"
                : "text-muted-foreground hover:bg-muted/70 hover:text-foreground"
            )}
          >
            <PanelRight className="size-4" />
          </button>
        </header>

        <div className="mx-auto flex w-full min-w-0 max-w-4xl flex-1 flex-col px-8 pt-6 pb-8">
          <div className="flex min-w-0 flex-1 flex-col">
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
                  {isViewingWorker ? "No messages yet" : "Start a conversation"}
                </p>
              </div>
            ) : (
              <div className="flex min-w-0 flex-1 flex-col gap-6 pb-6">
                {turns.map((turn) => {
                  const blocks = groupTurnEntries(turn.entries);
                  return (
                    <section
                      key={turn.id}
                      data-turn-id={turn.id}
                      className="flex min-w-0 flex-col gap-3"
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
                            <ActivityGroup
                              key={block.key}
                              items={block.items}
                            />
                          );
                        }

                        const { item } = block;

                        if (item.kind === "user_message") {
                          return (
                            <div key={item.id} className="flex min-w-0 justify-end">
                              <div className="max-w-[85%] rounded-lg border border-border bg-muted/75 px-4 py-2.5 text-sm leading-relaxed text-foreground whitespace-pre-wrap break-words [overflow-wrap:anywhere]">
                                {item.text ?? ""}
                              </div>
                            </div>
                          );
                        }

                        const isStreaming =
                          turn.status === "running" &&
                          item.status !== "completed";
                        return (
                          <div key={item.id} className="min-w-0 max-w-full py-0.5">
                            <MessageContent
                              text={item.text ?? ""}
                              isStreaming={isStreaming}
                              onOpenFile={handleOpenFile}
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
              disabled={!activeAgent || Boolean(loadError)}
              isRunning={isRunning}
              isSubmitting={isSubmitting}
              isInterrupting={isInterrupting}
              repoPath={workstream?.repo_path ?? null}
              onStop={async () => {
                await stopTurn();
              }}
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
      </div>

      <WorkstreamRightSidebar
        workstreamId={workstreamId}
        open={sidebarOpen}
        activeTab={sidebarTab}
        onTabChange={setSidebarTab}
        previewTarget={previewTarget}
        onSelectPreview={setPreviewTarget}
        workers={workers}
        selectedAgentId={selectedAgentId}
        onSelectWorker={(agentId) => setSelectedAgentId(agentId)}
        onPreviewUnavailable={handlePreviewUnavailable}
      />
    </div>
  );
}
