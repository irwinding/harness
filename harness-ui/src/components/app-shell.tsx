import * as React from "react";
import { useMemo, useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { Link, useNavigate } from "@tanstack/react-router";
import { AlertCircle, Moon, Plus, RefreshCw, Sun } from "lucide-react";

import { workstreamsQueryOptions } from "@/features/workstreams/api";
import { CreateWorkstreamDialog } from "@/features/workstreams/create-workstream-dialog";
import { THEME_PRESETS, useTheme } from "@/lib/theme";
import { cn } from "@/lib/utils";

interface AppShellProps {
  children: React.ReactNode;
}

export function AppShell({ children }: AppShellProps) {
  const { preset, mode, setPreset, toggleMode } = useTheme();
  const navigate = useNavigate();
  const [createOpen, setCreateOpen] = useState(false);

  const query = useQuery(workstreamsQueryOptions());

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
    <div className="flex min-h-screen bg-background text-foreground">
      <aside className="sticky top-0 flex h-screen w-64 shrink-0 flex-col border-r border-sidebar-border bg-sidebar text-sidebar-foreground">
        <Link
          to="/workstreams"
          className="flex items-center gap-2.5 border-b border-sidebar-border px-5 py-4 outline-none transition-colors hover:bg-background/40 focus-visible:ring-2 focus-visible:ring-inset focus-visible:ring-sidebar-ring"
        >
          <div className="flex size-7 items-center justify-center rounded-md bg-sidebar-primary text-sidebar-primary-foreground shadow-xs">
            <span className="font-mono text-xs font-semibold">H</span>
          </div>
          <div className="flex flex-col">
            <span className="text-sm font-semibold leading-none tracking-tight text-sidebar-foreground">
              Harness
            </span>
            <span className="mt-1 text-[11px] leading-none text-muted-foreground">
              Agent Workspace
            </span>
          </div>
        </Link>

        <nav
          className="flex flex-1 flex-col gap-1 overflow-y-auto p-3"
          aria-label="Workstreams"
        >
          <div className="flex items-center justify-between px-2.5 pb-1 pt-2">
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
              {workstreams.map((workstream) => (
                <Link
                  key={workstream.id}
                  to="/workstreams/$workstreamId"
                  params={{ workstreamId: workstream.id }}
                  title={workstream.name}
                  className="flex items-center gap-2 rounded-md px-2.5 py-2 text-sm font-medium text-muted-foreground transition-colors hover:bg-background/60 hover:text-sidebar-foreground"
                  activeProps={{
                    className:
                      "bg-card text-foreground shadow-xs ring-1 ring-border hover:bg-card hover:text-foreground",
                  }}
                >
                  <span
                    aria-hidden="true"
                    className={cn(
                      "size-1.5 shrink-0 rounded-full",
                      workstream.status === "active"
                        ? "bg-[var(--status-sage-dot)]"
                        : "bg-[var(--status-stone-dot)]"
                    )}
                  />
                  <span className="truncate">{workstream.name}</span>
                </Link>
              ))}
            </div>
          )}
        </nav>

        <div className="flex flex-col gap-2.5 border-t border-sidebar-border p-3">
          <div className="flex items-center justify-between px-1">
            <span className="text-[11px] font-medium uppercase tracking-wider text-muted-foreground">
              Theme
            </span>
            <button
              type="button"
              onClick={toggleMode}
              aria-label={`Switch to ${mode === "dark" ? "light" : "dark"} mode`}
              className="inline-flex items-center gap-1.5 rounded-md border border-border bg-card px-2 py-1 text-xs font-medium text-foreground transition-colors hover:bg-accent hover:text-accent-foreground cursor-pointer"
            >
              {mode === "dark" ? (
                <>
                  <Moon className="size-3.5 text-primary" />
                  <span>Dark</span>
                </>
              ) : (
                <>
                  <Sun className="size-3.5 text-primary" />
                  <span>Light</span>
                </>
              )}
            </button>
          </div>

          <div
            className="grid grid-cols-2 gap-1 rounded-md border border-border bg-background/70 p-1"
            role="group"
            aria-label="Theme preset"
          >
            {THEME_PRESETS.map((item) => {
              const active = preset === item.id;
              return (
                <button
                  key={item.id}
                  type="button"
                  onClick={() => setPreset(item.id)}
                  aria-pressed={active}
                  className={cn(
                    "rounded-sm px-2 py-1.5 text-xs font-medium transition-colors cursor-pointer truncate",
                    active
                      ? "bg-primary text-primary-foreground shadow-xs"
                      : "text-muted-foreground hover:bg-card/80 hover:text-foreground"
                  )}
                >
                  {item.label}
                </button>
              );
            })}
          </div>
        </div>
      </aside>

      <main className="flex-1 overflow-y-auto">
        <div className="mx-auto w-full max-w-5xl px-8 py-8">{children}</div>
      </main>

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
    </div>
  );
}
