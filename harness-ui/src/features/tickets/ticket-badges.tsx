import { cn } from "@/lib/utils";

import type { TicketPriority, TicketStatus } from "./api";

export const TICKET_STATUS_OPTIONS: Array<{
  value: TicketStatus;
  label: string;
}> = [
  { value: "todo", label: "Todo" },
  { value: "in_progress", label: "In Progress" },
  { value: "in_review", label: "In Review" },
  { value: "done", label: "Done" },
  { value: "canceled", label: "Canceled" },
];

export const TICKET_PRIORITY_OPTIONS: Array<{
  value: TicketPriority;
  label: string;
}> = [
  { value: "low", label: "Low" },
  { value: "medium", label: "Medium" },
  { value: "high", label: "High" },
  { value: "urgent", label: "Urgent" },
];

const STATUS_STYLE: Record<
  TicketStatus,
  { label: string; pill: string; dot: string }
> = {
  todo: {
    label: "Todo",
    pill: "border-[var(--status-stone-border)] bg-[var(--status-stone-bg)] text-[var(--status-stone-fg)]",
    dot: "bg-[var(--status-stone-dot)]",
  },
  in_progress: {
    label: "In Progress",
    pill: "border-[var(--status-amber-border)] bg-[var(--status-amber-bg)] text-[var(--status-amber-fg)]",
    dot: "bg-[var(--status-amber-dot)]",
  },
  in_review: {
    label: "In Review",
    pill: "border-[var(--role-orchestrator-border)] bg-[var(--role-orchestrator-bg)] text-[var(--role-orchestrator-fg)]",
    dot: "bg-primary",
  },
  done: {
    label: "Done",
    pill: "border-[var(--status-sage-border)] bg-[var(--status-sage-bg)] text-[var(--status-sage-fg)]",
    dot: "bg-[var(--status-sage-dot)]",
  },
  canceled: {
    label: "Canceled",
    pill: "border-[var(--status-stone-border)] bg-muted/60 text-muted-foreground",
    dot: "bg-muted-foreground/60",
  },
};

const PRIORITY_STYLE: Record<TicketPriority, { label: string; pill: string }> =
  {
    low: {
      label: "Low",
      pill: "border-[var(--status-stone-border)] bg-transparent text-muted-foreground",
    },
    medium: {
      label: "Medium",
      pill: "border-[var(--status-stone-border)] bg-[var(--status-stone-bg)] text-[var(--status-stone-fg)]",
    },
    high: {
      label: "High",
      pill: "border-[var(--status-amber-border)] bg-[var(--status-amber-bg)] text-[var(--status-amber-fg)]",
    },
    urgent: {
      label: "Urgent",
      pill: "border-[var(--status-crimson-border)] bg-[var(--status-crimson-bg)] text-[var(--status-crimson-fg)]",
    },
  };

export function TicketStatusBadge({
  status,
  className,
}: {
  status: TicketStatus;
  className?: string;
}) {
  const meta = STATUS_STYLE[status];
  return (
    <span
      className={cn(
        "inline-flex items-center gap-1.5 rounded-full border px-2.5 py-0.5 text-xs font-medium whitespace-nowrap shrink-0",
        meta.pill,
        className
      )}
    >
      <span
        className={cn("inline-flex size-1.5 rounded-full", meta.dot)}
        aria-hidden="true"
      />
      {meta.label}
    </span>
  );
}

export function TicketPriorityBadge({
  priority,
  className,
}: {
  priority: TicketPriority;
  className?: string;
}) {
  const meta = PRIORITY_STYLE[priority];
  return (
    <span
      className={cn(
        "inline-flex items-center rounded-full border px-2 py-0.5 text-[11px] font-medium whitespace-nowrap shrink-0",
        meta.pill,
        className
      )}
    >
      {meta.label}
    </span>
  );
}
