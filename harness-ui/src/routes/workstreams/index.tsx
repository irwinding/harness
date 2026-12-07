import { useMemo, useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { createFileRoute, Link } from "@tanstack/react-router";
import {
  AlertCircle,
  ArrowRight,
  Clock,
  FolderOpen,
  Layers,
  Plus,
  RefreshCw,
} from "lucide-react";

import { StatusBadge } from "@/components/status-badge";
import { Button } from "@/components/ui/button";
import {
  Card,
  CardContent,
  CardDescription,
  CardFooter,
  CardHeader,
  CardTitle,
} from "@/components/ui/card";
import { Separator } from "@/components/ui/separator";
import {
  type Workstream,
  workstreamsQueryOptions,
} from "@/features/workstreams/api";
import { CreateWorkstreamDialog } from "@/features/workstreams/create-workstream-dialog";
import { ApiError } from "@/lib/api";
import { cn } from "@/lib/utils";

export const Route = createFileRoute("/workstreams/")({
  component: WorkstreamsPage,
});

const dateTimeFormatter = new Intl.DateTimeFormat(undefined, {
  dateStyle: "medium",
  timeStyle: "short",
});

function formatTimestamp(iso: string): string {
  const parsed = Date.parse(iso);
  if (Number.isNaN(parsed)) {
    return iso;
  }
  return dateTimeFormatter.format(parsed);
}

function WorkstreamsLoadingSkeleton() {
  return (
    <div
      className="grid gap-4 md:grid-cols-2"
      aria-label="Loading workstreams"
      aria-busy="true"
    >
      {[0, 1, 2, 3].map((index) => (
        <Card key={index} className="overflow-hidden">
          <CardHeader className="gap-3">
            <div className="flex items-start justify-between gap-3">
              <div className="h-5 w-44 animate-pulse rounded bg-muted" />
              <div className="h-5 w-16 animate-pulse rounded-full bg-muted" />
            </div>
            <div className="h-3.5 w-36 animate-pulse rounded bg-muted" />
          </CardHeader>
          <CardContent className="flex flex-col gap-3">
            <div className="h-9 w-full animate-pulse rounded-md bg-muted" />
            <div className="flex items-center justify-between pt-1">
              <div className="h-3.5 w-32 animate-pulse rounded bg-muted" />
              <div className="h-3.5 w-14 animate-pulse rounded bg-muted" />
            </div>
          </CardContent>
        </Card>
      ))}
    </div>
  );
}

function WorkstreamsErrorCard({
  error,
  onRetry,
  isRetrying,
}: {
  error: Error;
  onRetry: () => void;
  isRetrying: boolean;
}) {
  const statusLabel =
    error instanceof ApiError ? `HTTP ${error.status}` : "Network error";

  return (
    <Card className="border-[var(--status-crimson-border)] bg-card">
      <CardHeader>
        <div className="flex items-start gap-3">
          <div className="flex size-9 shrink-0 items-center justify-center rounded-md border border-[var(--status-crimson-border)] bg-[var(--status-crimson-bg)] text-[var(--status-crimson-fg)]">
            <AlertCircle className="size-4" />
          </div>
          <div className="flex flex-col gap-1">
            <CardTitle>Unable to load workstreams</CardTitle>
            <CardDescription>
              {statusLabel}: {error.message}
            </CardDescription>
          </div>
        </div>
      </CardHeader>
      <CardFooter className="border-t border-border pt-4">
        <Button
          variant="outline"
          size="sm"
          onClick={onRetry}
          disabled={isRetrying}
        >
          <RefreshCw
            className={cn("size-3.5", isRetrying && "animate-spin")}
          />
          {isRetrying ? "Retrying..." : "Retry"}
        </Button>
      </CardFooter>
    </Card>
  );
}

function WorkstreamsEmptyState({ onCreate }: { onCreate: () => void }) {
  return (
    <Card className="border-dashed bg-card">
      <CardHeader>
        <div className="flex items-center gap-3">
          <div className="flex size-10 shrink-0 items-center justify-center rounded-md border border-border bg-muted text-muted-foreground">
            <Layers className="size-5" />
          </div>
          <div>
            <CardTitle>No workstreams yet</CardTitle>
            <CardDescription className="mt-1">
              Create your first workstream to provision an isolated workspace
              and orchestrator agent.
            </CardDescription>
          </div>
        </div>
      </CardHeader>
      <CardFooter className="border-t border-border pt-4">
        <Button size="sm" onClick={onCreate}>
          <Plus className="size-4" />
          Create Workstream
        </Button>
      </CardFooter>
    </Card>
  );
}

function WorkstreamCard({ workstream }: { workstream: Workstream }) {
  return (
    <Link
      to="/workstreams/$workstreamId"
      params={{ workstreamId: workstream.id }}
      className="group block rounded-lg outline-none focus-visible:ring-2 focus-visible:ring-ring focus-visible:ring-offset-2 focus-visible:ring-offset-background"
    >
      <Card className="h-full transition-colors group-hover:border-ring/60">
        <CardHeader className="gap-2">
          <div className="flex items-start justify-between gap-3">
            <CardTitle className="truncate leading-snug group-hover:text-primary transition-colors">
              {workstream.name}
            </CardTitle>
            <StatusBadge status={workstream.status} />
          </div>
          <p className="font-mono text-xs text-muted-foreground truncate">
            {workstream.id}
          </p>
        </CardHeader>

        <CardContent className="flex flex-1 flex-col justify-between gap-4">
          <div className="flex items-center gap-2 rounded-md border border-border bg-background px-3 py-2 text-xs text-muted-foreground">
            <FolderOpen className="size-3.5 shrink-0 text-muted-foreground" />
            <code
              className="truncate font-mono text-foreground"
              title={workstream.workspace_path}
            >
              {workstream.workspace_path}
            </code>
          </div>

          <div className="flex items-center justify-between gap-3 text-xs text-muted-foreground">
            <span className="inline-flex items-center gap-1.5">
              <Clock className="size-3.5 shrink-0" />
              <time dateTime={workstream.created_at}>
                {formatTimestamp(workstream.created_at)}
              </time>
            </span>
            <span className="inline-flex items-center gap-1 font-medium text-foreground group-hover:text-primary transition-colors">
              Open
              <ArrowRight className="size-3.5 transition-transform group-hover:translate-x-0.5" />
            </span>
          </div>
        </CardContent>
      </Card>
    </Link>
  );
}

function WorkstreamsPage() {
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
    <div className="flex flex-col gap-6">
      <header className="flex flex-col gap-3 sm:flex-row sm:items-end sm:justify-between">
        <div>
          <h1 className="text-2xl font-semibold tracking-tight text-foreground">
            Workstreams
          </h1>
          <p className="mt-1 text-sm text-muted-foreground">
            Isolated workspaces coordinating orchestrator and worker agents.
          </p>
        </div>
        <div className="flex items-center gap-2">
          <Button
            variant="outline"
            size="sm"
            onClick={() => void query.refetch()}
            disabled={query.isFetching}
          >
            <RefreshCw
              className={cn("size-3.5", query.isFetching && "animate-spin")}
            />
            Refresh
          </Button>
          <Button size="sm" onClick={() => setCreateOpen(true)}>
            <Plus className="size-4" />
            New Workstream
          </Button>
        </div>
      </header>

      <Separator />

      {query.isPending ? (
        <WorkstreamsLoadingSkeleton />
      ) : query.isError ? (
        <WorkstreamsErrorCard
          error={query.error}
          onRetry={() => void query.refetch()}
          isRetrying={query.isFetching}
        />
      ) : workstreams.length === 0 ? (
        <WorkstreamsEmptyState onCreate={() => setCreateOpen(true)} />
      ) : (
        <div className="grid gap-4 md:grid-cols-2">
          {workstreams.map((workstream) => (
            <WorkstreamCard key={workstream.id} workstream={workstream} />
          ))}
        </div>
      )}

      <CreateWorkstreamDialog
        open={createOpen}
        onOpenChange={setCreateOpen}
      />
    </div>
  );
}
