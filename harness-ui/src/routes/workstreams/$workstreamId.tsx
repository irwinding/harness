import { useEffect, useRef } from "react";
import { useQuery } from "@tanstack/react-query";
import { createFileRoute } from "@tanstack/react-router";
import { AlertCircle, Folder, MessageSquare, RefreshCw } from "lucide-react";

import { Button } from "@/components/ui/button";
import { ApprovalRequestCard } from "@/features/thread/approval-request-card";
import { MessageContent } from "@/features/thread/message-content";
import { PromptComposer } from "@/features/thread/prompt-composer";
import { ToolItemCard } from "@/features/thread/tool-item-card";
import { useWorkstreamThread } from "@/features/thread/use-workstream-thread";
import { workstreamsQueryOptions } from "@/features/workstreams/api";

export const Route = createFileRoute("/workstreams/$workstreamId")({
  component: WorkstreamThreadPage,
});

function getAnchoredFolderName(
  workspacePath: string,
  workstreamId: string
): string | null {
  if (!workspacePath.startsWith("/")) {
    return null;
  }
  if (workspacePath.endsWith(`/workspaces/${workstreamId}`)) {
    return null;
  }
  const trimmed = workspacePath.replace(/\/+$/, "");
  if (!trimmed) {
    return "/";
  }
  const lastSlash = trimmed.lastIndexOf("/");
  return lastSlash >= 0 ? trimmed.slice(lastSlash + 1) : trimmed;
}

function WorkstreamThreadPage() {
  const { workstreamId } = Route.useParams();

  const workstreamsQuery = useQuery(workstreamsQueryOptions());
  const workstream = workstreamsQuery.data?.find((w) => w.id === workstreamId);
  const anchoredFolderName = workstream
    ? getAnchoredFolderName(workstream.workspace_path, workstream.id)
    : null;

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
    sendPrompt,
    sendError,
    clearSendError,
    decideApproval,
  } = useWorkstreamThread(workstreamId);

  const bottomRef = useRef<HTMLDivElement | null>(null);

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
    bottomRef.current?.scrollIntoView({ behavior: "smooth", block: "end" });
  }, [scrollSignature]);

  const isInitialLoading = isLoadingAgents || isLoadingThread;
  const loadError = agentsError ?? threadError;

  return (
    <div className="flex min-h-[calc(100vh-4rem)] flex-col">
      <header className="mb-6 flex items-center justify-between gap-3 border-b border-border pb-3">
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

          {anchoredFolderName && workstream && (
            <span
              data-slot="workspace-folder-badge"
              title={workstream.workspace_path}
              className="inline-flex max-w-[14rem] shrink-0 items-center gap-1.5 rounded-md border border-border bg-muted/60 px-2 py-0.5 text-xs font-medium text-muted-foreground"
            >
              <Folder className="size-3 shrink-0" />
              <span className="truncate">{anchoredFolderName}</span>
            </span>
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
            {turns.map((turn) => (
              <section
                key={turn.id}
                data-turn-id={turn.id}
                className="flex flex-col gap-3"
              >
                {turn.entries.map((entry) => {
                  if (entry.type === "approval") {
                    return (
                      <ApprovalRequestCard
                        key={`approval-${entry.approval.requestId}`}
                        approval={entry.approval}
                        onDecide={decideApproval}
                      />
                    );
                  }

                  const { item } = entry;

                  if (item.kind === "user_message") {
                    return (
                      <div key={item.id} className="flex justify-end">
                        <div className="max-w-[85%] rounded-lg border border-border bg-muted/75 px-4 py-2.5 text-sm leading-relaxed text-foreground whitespace-pre-wrap break-words">
                          {item.text ?? ""}
                        </div>
                      </div>
                    );
                  }

                  if (item.kind === "agent_message") {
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
                  }

                  return <ToolItemCard key={item.id} item={item} />;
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
            ))}
            <div ref={bottomRef} />
          </div>
        )}
      </div>

      <PromptComposer
        disabled={!orchestrator || Boolean(loadError)}
        isRunning={isRunning}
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
  );
}
