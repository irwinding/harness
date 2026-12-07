import { useMemo, useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { createFileRoute, Link, useNavigate } from "@tanstack/react-router";
import {
  AlertCircle,
  FileText,
  Layers,
  Plus,
  RefreshCw,
} from "lucide-react";

import { Button } from "@/components/ui/button";
import {
  Card,
  CardDescription,
  CardFooter,
  CardHeader,
  CardTitle,
} from "@/components/ui/card";
import {
  type TicketStatus,
  ticketsQueryOptions,
} from "@/features/tickets/api";
import { CreateTicketDialog } from "@/features/tickets/create-ticket-dialog";
import {
  TICKET_STATUS_OPTIONS,
  TicketPriorityBadge,
  TicketStatusBadge,
} from "@/features/tickets/ticket-badges";
import { workstreamsQueryOptions } from "@/features/workstreams/api";
import { cn } from "@/lib/utils";

export const Route = createFileRoute("/tickets/")({
  component: TicketsListPage,
});

type FilterValue = "all" | TicketStatus;

const FILTER_PILLS: Array<{ value: FilterValue; label: string }> = [
  { value: "all", label: "All" },
  ...TICKET_STATUS_OPTIONS,
];

function TicketsListPage() {
  const navigate = useNavigate();
  const [statusFilter, setStatusFilter] = useState<FilterValue>("all");
  const [createOpen, setCreateOpen] = useState(false);

  const ticketsQuery = useQuery(
    ticketsQueryOptions(
      statusFilter === "all" ? undefined : { status: statusFilter }
    )
  );
  const workstreamsQuery = useQuery(workstreamsQueryOptions());

  const workstreamNameById = useMemo(() => {
    const map = new Map<string, string>();
    for (const ws of workstreamsQuery.data ?? []) {
      map.set(ws.id, ws.name);
    }
    return map;
  }, [workstreamsQuery.data]);

  const tickets = ticketsQuery.data ?? [];

  return (
    <div className="flex flex-col gap-6">
      <header className="flex flex-wrap items-start justify-between gap-4">
        <div className="flex flex-col gap-1">
          <h1 className="text-2xl font-semibold tracking-tight text-foreground">
            Tickets
          </h1>
          <p className="text-sm text-muted-foreground">
            Local-first Markdown specs and issues stored in{" "}
            <code className="rounded bg-muted px-1.5 py-0.5 text-xs">
              tickets/
            </code>
            .
          </p>
        </div>

        <Button size="sm" onClick={() => setCreateOpen(true)}>
          <Plus className="size-4" />
          New Ticket
        </Button>
      </header>

      {/* Status filter pills */}
      <div
        role="tablist"
        aria-label="Filter tickets by status"
        className="flex flex-wrap items-center gap-1.5"
      >
        {FILTER_PILLS.map((pill) => {
          const active = statusFilter === pill.value;
          return (
            <button
              key={pill.value}
              type="button"
              role="tab"
              aria-selected={active}
              onClick={() => setStatusFilter(pill.value)}
              className={cn(
                "rounded-full border px-3 py-1 text-xs font-medium transition-colors cursor-pointer outline-none focus-visible:ring-2 focus-visible:ring-ring/40",
                active
                  ? "border-primary bg-primary text-primary-foreground shadow-xs"
                  : "border-border bg-card text-muted-foreground hover:bg-accent hover:text-accent-foreground"
              )}
            >
              {pill.label}
            </button>
          );
        })}
      </div>

      {/* Ticket list */}
      {ticketsQuery.isPending ? (
        <div className="flex flex-col gap-2" aria-busy="true">
          {[0, 1, 2, 3].map((i) => (
            <div
              key={i}
              className="h-12 w-full animate-pulse rounded-lg border border-border bg-card/70"
            />
          ))}
        </div>
      ) : ticketsQuery.isError ? (
        <div className="flex items-center justify-between gap-4 rounded-lg border border-[var(--status-crimson-border)] bg-[var(--status-crimson-bg)] p-4 text-sm text-[var(--status-crimson-fg)]">
          <div className="flex items-center gap-2">
            <AlertCircle className="size-4 shrink-0" />
            <span>Failed to load tickets.</span>
          </div>
          <Button
            size="sm"
            variant="outline"
            onClick={() => void ticketsQuery.refetch()}
            disabled={ticketsQuery.isFetching}
          >
            <RefreshCw
              className={cn(
                "size-3.5",
                ticketsQuery.isFetching && "animate-spin"
              )}
            />
            Retry
          </Button>
        </div>
      ) : tickets.length === 0 ? (
        <Card className="border-dashed bg-card">
          <CardHeader>
            <div className="flex items-center gap-3">
              <div className="flex size-10 shrink-0 items-center justify-center rounded-md border border-border bg-muted text-muted-foreground">
                <FileText className="size-5" />
              </div>
              <div>
                <CardTitle>
                  {statusFilter === "all"
                    ? "No tickets yet"
                    : `No ${FILTER_PILLS.find((p) => p.value === statusFilter)?.label.toLowerCase()} tickets`}
                </CardTitle>
                <CardDescription className="mt-1">
                  Create a ticket to write its spec in TipTap and save it as a
                  local Markdown file.
                </CardDescription>
              </div>
            </div>
          </CardHeader>
          <CardFooter className="border-t border-border pt-4">
            <Button size="sm" onClick={() => setCreateOpen(true)}>
              <Plus className="size-4" />
              New Ticket
            </Button>
          </CardFooter>
        </Card>
      ) : (
        <div className="overflow-hidden rounded-lg border border-border bg-card shadow-xs">
          <ul className="divide-y divide-border">
            {tickets.map((ticket) => {
              const workstreamName = ticket.workstream_id
                ? workstreamNameById.get(ticket.workstream_id)
                : undefined;

              return (
                <li key={ticket.id}>
                  <Link
                    to="/tickets/$ticketId"
                    params={{ ticketId: ticket.id }}
                    className="flex flex-wrap items-center justify-between gap-3 px-4 py-3 transition-colors hover:bg-accent/40 focus-visible:bg-accent/50 outline-none"
                  >
                    <div className="flex min-w-0 flex-1 items-center gap-3">
                      <span className="shrink-0 font-mono text-xs font-medium text-muted-foreground">
                        {ticket.key}
                      </span>
                      <span className="truncate text-sm font-medium text-foreground">
                        {ticket.title}
                      </span>
                    </div>

                    <div className="flex flex-wrap items-center gap-2">
                      {workstreamName && (
                        <span className="inline-flex max-w-[180px] items-center gap-1 rounded-md border border-border bg-muted/60 px-2 py-0.5 text-xs text-muted-foreground">
                          <Layers className="size-3 shrink-0" />
                          <span className="truncate">{workstreamName}</span>
                        </span>
                      )}
                      <TicketPriorityBadge priority={ticket.priority} />
                      <TicketStatusBadge status={ticket.status} />
                    </div>
                  </Link>
                </li>
              );
            })}
          </ul>
        </div>
      )}

      <CreateTicketDialog
        open={createOpen}
        onOpenChange={setCreateOpen}
        onCreated={(created) => {
          void navigate({
            to: "/tickets/$ticketId",
            params: { ticketId: created.id },
          });
        }}
      />
    </div>
  );
}
