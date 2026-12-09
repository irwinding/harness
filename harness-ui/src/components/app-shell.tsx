import * as React from "react";
import { useCallback, useEffect, useMemo, useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { Link, useNavigate, useRouterState } from "@tanstack/react-router";
import { AlertCircle, Check, FileText, PanelLeft, Plus, RefreshCw, Settings } from "lucide-react";

import { SettingsDialog } from "@/components/settings-dialog";
import { workstreamAgentsQueryOptions } from "@/features/agents/api";
import {
  type Workstream,
  updateWorkstream,
  workstreamsQueryKey,
  workstreamsQueryOptions,
} from "@/features/workstreams/api";
import { CreateWorkstreamDialog } from "@/features/workstreams/create-workstream-dialog";
import { RenameWorkstreamDialog } from "@/features/workstreams/rename-workstream-dialog";
import { WorkstreamContextMenu } from "@/features/workstreams/workstream-context-menu";
import { ApiError } from "@/lib/api";
import { cn } from "@/lib/utils";

interface AppShellProps {
  children: React.ReactNode;
}

interface ContextMenuState {
  workstream: Workstream;
  x: number;
  y: number;
}

interface FeedbackToast {
  kind: "success" | "error";
  message: string;
}

const LEFT_SIDEBAR_STORAGE_KEY = "harness.leftSidebarOpen";

interface LeftSidebarContextValue {
  open: boolean;
  toggle: () => void;
}

const LeftSidebarContext = React.createContext<LeftSidebarContextValue>({
  open: true,
  toggle: () => {},
});

export function useLeftSidebar(): LeftSidebarContextValue {
  return React.useContext(LeftSidebarContext);
}

function readInitialLeftSidebarOpen(): boolean {
  if (typeof window === "undefined") return true;
  try {
    const raw = window.localStorage.getItem(LEFT_SIDEBAR_STORAGE_KEY);
    if (raw === null) return true;
    return raw === "true";
  } catch {
    return true;
  }
}

export function AppShell({ children }: AppShellProps) {
  const navigate = useNavigate();
  const queryClient = useQueryClient();
  const pathname = useRouterState({ select: (s) => s.location.pathname });

  const [leftSidebarOpen, setLeftSidebarOpen] = useState<boolean>(
    readInitialLeftSidebarOpen
  );
  const [createOpen, setCreateOpen] = useState(false);
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [contextMenu, setContextMenu] = useState<ContextMenuState | null>(null);
  const [renameTarget, setRenameTarget] = useState<Workstream | null>(null);
  const [feedback, setFeedback] = useState<FeedbackToast | null>(null);

  const query = useQuery(workstreamsQueryOptions());

  const toggleLeftSidebar = useCallback(() => {
    setLeftSidebarOpen((prev) => {
      const next = !prev;
      try {
        window.localStorage.setItem(LEFT_SIDEBAR_STORAGE_KEY, String(next));
      } catch {
        // Ignore storage write errors.
      }
      return next;
    });
  }, []);

  const leftSidebarContextValue = useMemo(
    () => ({ open: leftSidebarOpen, toggle: toggleLeftSidebar }),
    [leftSidebarOpen, toggleLeftSidebar]
  );

  const showFeedback = useCallback(
    (kind: FeedbackToast["kind"], message: string) => {
      setFeedback({ kind, message });
    },
    []
  );

  useEffect(() => {
    if (!feedback) {
      return;
    }
    const timer = window.setTimeout(() => {
      setFeedback(null);
    }, 2600);
    return () => window.clearTimeout(timer);
  }, [feedback]);

  const archiveMutation = useMutation({
    mutationFn: (id: string) => updateWorkstream(id, { status: "archived" }),
    onSuccess: async (archived) => {
      await queryClient.invalidateQueries({ queryKey: workstreamsQueryKey });
      if (pathname === `/workstreams/${archived.id}`) {
        void navigate({ to: "/workstreams" });
      }
      showFeedback("success", `Archived "${archived.name}"`);
    },
    onError: (err) => {
      const msg =
        err instanceof ApiError
          ? `Failed to archive (${err.status}): ${err.message}`
          : err.message;
      showFeedback("error", msg);
    },
  });

  const handleCopySessionId = useCallback(
    async (workstream: Workstream) => {
      try {
        const agents = await queryClient.fetchQuery(
          workstreamAgentsQueryOptions(workstream.id)
        );
        const orchestrator = agents.find(
          (agent) => agent.role_name === "orchestrator"
        );
        const threadId = orchestrator?.thread_id;
        if (!threadId) {
          showFeedback("error", "No session ID available yet");
          return;
        }
        await navigator.clipboard.writeText(threadId);
        showFeedback("success", "Copied session ID");
      } catch (err) {
        const msg =
          err instanceof Error ? err.message : "Failed to copy session ID";
        showFeedback("error", msg);
      }
    },
    [queryClient, showFeedback]
  );

  const workstreams = useMemo(() => {
    if (!query.data) {
      return [];
    }
    return [...query.data].sort((a, b) => {
      const aTime = Date.parse(a.created_at);
      const bTime = Date.parse(b.created_at);
      if (Number.isNaN(aTime) || Number.isNaN(bTime)) {
        return b.created_at.localeCompare(a.created_at);
      }
      return bTime - aTime;
    });
  }, [query.data]);

  return (
    <LeftSidebarContext.Provider value={leftSidebarContextValue}>
      <div className="flex min-h-screen bg-background text-foreground">
        {leftSidebarOpen && (
          <aside className="sticky top-0 flex h-screen w-64 shrink-0 flex-col border-r border-sidebar-border bg-sidebar text-sidebar-foreground">
            <div className="flex h-12 shrink-0 items-center justify-between gap-2 px-3">
              <Link
                to="/workstreams"
                className="flex min-w-0 items-center gap-2.5 rounded-md px-2 py-1.5 outline-none transition-colors hover:bg-background/40 focus-visible:ring-2 focus-visible:ring-sidebar-ring"
              >
                <div className="flex size-7 shrink-0 items-center justify-center rounded-md bg-sidebar-primary text-sidebar-primary-foreground shadow-xs">
                  <span className="font-mono text-xs font-semibold">H</span>
                </div>
                <div className="flex min-w-0 flex-col">
                  <span className="text-sm font-semibold leading-none tracking-tight text-sidebar-foreground">
                    Harness
                  </span>
                  <span className="mt-1 text-[11px] leading-none text-muted-foreground">
                    Agent Workspace
                  </span>
                </div>
              </Link>
              <button
                type="button"
                onClick={toggleLeftSidebar}
                aria-label="Collapse sidebar"
                title="Collapse sidebar"
                className="inline-flex size-7 shrink-0 items-center justify-center rounded-md text-muted-foreground transition-colors hover:bg-background/70 hover:text-sidebar-foreground focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-sidebar-ring cursor-pointer"
              >
                <PanelLeft className="size-4" />
              </button>
            </div>

        <nav
          className="flex flex-1 flex-col gap-1 overflow-y-auto p-3"
          aria-label="Workspace navigation"
        >
          <Link
            to="/tickets"
            className="flex items-center gap-2.5 rounded-md px-2.5 py-2 text-sm font-medium text-muted-foreground transition-colors hover:bg-background/60 hover:text-sidebar-foreground"
            activeProps={{
              className:
                "bg-card text-foreground shadow-xs ring-1 ring-border hover:bg-card hover:text-foreground",
            }}
          >
            <FileText className="size-4 shrink-0" />
            <span>Tickets</span>
          </Link>

          <div className="flex items-center justify-between px-2.5 pb-1 pt-3">
            <Link
              to="/workstreams"
              className="text-xs font-medium text-muted-foreground transition-colors hover:text-sidebar-foreground"
            >
              Workstreams
            </Link>
            <button
              type="button"
              onClick={() => setCreateOpen(true)}
              aria-label="New Workstream"
              title="New Workstream"
              className="inline-flex size-6 items-center justify-center rounded-md text-muted-foreground transition-colors hover:bg-background/70 hover:text-sidebar-foreground focus-visible:ring-2 focus-visible:ring-sidebar-ring outline-none cursor-pointer"
            >
              <Plus className="size-4" strokeWidth={1.75} />
            </button>
          </div>

          {query.isPending ? (
            <div
              className="flex flex-col gap-1.5 px-1 pt-1"
              aria-label="Loading workstreams"
              aria-busy="true"
            >
              {[0, 1, 2].map((index) => (
                <div
                  key={index}
                  className="h-8 w-full animate-pulse rounded-md bg-background/60"
                />
              ))}
            </div>
          ) : query.isError ? (
            <div className="mt-1 flex flex-col gap-2 rounded-md border border-[var(--status-crimson-border)] bg-[var(--status-crimson-bg)] p-2.5 text-xs text-[var(--status-crimson-fg)]">
              <div className="flex items-start gap-1.5">
                <AlertCircle className="mt-0.5 size-3.5 shrink-0" />
                <span className="leading-snug">Failed to load workstreams</span>
              </div>
              <button
                type="button"
                onClick={() => void query.refetch()}
                disabled={query.isFetching}
                className="inline-flex w-fit items-center gap-1.5 rounded-md border border-[var(--status-crimson-border)] bg-card px-2 py-1 text-[11px] font-medium text-foreground transition-colors hover:bg-accent cursor-pointer disabled:opacity-50"
              >
                <RefreshCw
                  className={cn("size-3", query.isFetching && "animate-spin")}
                />
                {query.isFetching ? "Retrying..." : "Retry"}
              </button>
            </div>
          ) : workstreams.length === 0 ? (
            <p className="px-2.5 py-2 text-xs text-muted-foreground">
              No workstreams yet
            </p>
          ) : (
            <div className="flex flex-col gap-0.5">
              {workstreams.map((workstream) => {
                const isMenuOpen = contextMenu?.workstream.id === workstream.id;
                return (
                  <Link
                    key={workstream.id}
                    to="/workstreams/$workstreamId"
                    params={{ workstreamId: workstream.id }}
                    title={workstream.name}
                    onContextMenu={(event) => {
                      event.preventDefault();
                      setContextMenu({
                        workstream,
                        x: event.clientX,
                        y: event.clientY,
                      });
                    }}
                    className={cn(
                      "flex items-center rounded-md px-2.5 py-2 text-sm font-medium transition-colors",
                      isMenuOpen &&
                        "bg-foreground/[0.06] text-sidebar-foreground ring-1 ring-sidebar-ring/60"
                    )}
                    inactiveProps={{
                      className:
                        "text-muted-foreground hover:bg-foreground/[0.06] hover:text-sidebar-foreground",
                    }}
                    activeProps={{
                      className:
                        "bg-foreground/[0.08] text-foreground hover:bg-foreground/[0.08] hover:text-foreground",
                    }}
                  >
                    <span className="truncate">{workstream.name}</span>
                  </Link>
                );
              })}
            </div>
          )}
        </nav>

            <div className="border-t border-sidebar-border p-3">
              <button
                type="button"
                onClick={() => setSettingsOpen(true)}
                aria-label="Settings"
                className="flex w-full items-center gap-2.5 rounded-md px-2.5 py-2 text-sm font-medium text-muted-foreground transition-colors hover:bg-background/60 hover:text-sidebar-foreground focus-visible:ring-2 focus-visible:ring-sidebar-ring outline-none cursor-pointer"
              >
                <Settings className="size-4 shrink-0" />
                <span>Settings</span>
              </button>
            </div>
          </aside>
        )}

        {/^\/workstreams\/[^/]+$/.test(pathname) ? (
          <main className="flex min-w-0 flex-1">{children}</main>
        ) : (
          <main className="relative flex-1">
            {!leftSidebarOpen && (
              <div className="sticky top-0 z-20 flex h-12 items-center px-4">
                <button
                  type="button"
                  onClick={toggleLeftSidebar}
                  aria-label="Expand sidebar"
                  title="Expand sidebar"
                  className="inline-flex size-7 items-center justify-center rounded-md text-muted-foreground transition-colors hover:bg-muted/70 hover:text-foreground focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring cursor-pointer"
                >
                  <PanelLeft className="size-4" />
                </button>
              </div>
            )}
            <div
              className={cn(
                "mx-auto w-full max-w-5xl px-8",
                leftSidebarOpen ? "py-8" : "pb-8 pt-2"
              )}
            >
              {children}
            </div>
          </main>
        )}

      {contextMenu && (
        <WorkstreamContextMenu
          workstream={contextMenu.workstream}
          x={contextMenu.x}
          y={contextMenu.y}
          onClose={() => setContextMenu(null)}
          onRename={(ws) => setRenameTarget(ws)}
          onCopySessionId={(ws) => {
            void handleCopySessionId(ws);
          }}
          onArchive={(ws) => {
            archiveMutation.mutate(ws.id);
          }}
        />
      )}

      <CreateWorkstreamDialog
        open={createOpen}
        onOpenChange={setCreateOpen}
        onCreated={(created) => {
          void navigate({
            to: "/workstreams/$workstreamId",
            params: { workstreamId: created.workstream.id },
          });
        }}
      />

      <RenameWorkstreamDialog
        workstream={renameTarget}
        open={renameTarget !== null}
        onOpenChange={(open) => {
          if (!open) {
            setRenameTarget(null);
          }
        }}
        onRenamed={(updated) => {
          showFeedback("success", `Renamed to "${updated.name}"`);
        }}
      />

      <SettingsDialog open={settingsOpen} onOpenChange={setSettingsOpen} />

      {feedback && (
        <div
          role="status"
          aria-live="polite"
          className={cn(
            "fixed bottom-4 right-4 z-50 flex items-center gap-2 rounded-md border px-3 py-2 text-xs font-medium shadow-md",
            feedback.kind === "success"
              ? "border-border bg-popover text-popover-foreground"
              : "border-[var(--status-crimson-border)] bg-[var(--status-crimson-bg)] text-[var(--status-crimson-fg)]"
          )}
        >
          {feedback.kind === "success" ? (
            <Check className="size-3.5 shrink-0 text-[var(--status-sage-fg)]" />
          ) : (
            <AlertCircle className="size-3.5 shrink-0" />
          )}
          <span>{feedback.message}</span>
        </div>
      )}
      </div>
    </LeftSidebarContext.Provider>
  );
}
