import { cn } from "@/lib/utils";

export type WorkstreamStatus = "active" | "archived";
export type AgentStatus = "idle" | "running" | "done" | "error";
export type AgentRole = "orchestrator" | "worker";

type BadgeTone =
  | "sage"
  | "amber"
  | "stone"
  | "crimson"
  | "role-orchestrator"
  | "role-worker";

const TONE_STYLES: Record<BadgeTone, string> = {
  sage: "border-[var(--status-sage-border)] bg-[var(--status-sage-bg)] text-[var(--status-sage-fg)]",
  amber:
    "border-[var(--status-amber-border)] bg-[var(--status-amber-bg)] text-[var(--status-amber-fg)]",
  stone:
    "border-[var(--status-stone-border)] bg-[var(--status-stone-bg)] text-[var(--status-stone-fg)]",
  crimson:
    "border-[var(--status-crimson-border)] bg-[var(--status-crimson-bg)] text-[var(--status-crimson-fg)]",
  "role-orchestrator":
    "border-[var(--role-orchestrator-border)] bg-[var(--role-orchestrator-bg)] text-[var(--role-orchestrator-fg)]",
  "role-worker":
    "border-[var(--role-worker-border)] bg-[var(--role-worker-bg)] text-[var(--role-worker-fg)]",
};

const DOT_STYLES: Partial<Record<BadgeTone, string>> = {
  sage: "bg-[var(--status-sage-dot)]",
  amber: "bg-[var(--status-amber-dot)]",
  stone: "bg-[var(--status-stone-dot)]",
  crimson: "bg-[var(--status-crimson-dot)]",
};

const STATUS_META: Record<
  WorkstreamStatus | AgentStatus | AgentRole,
  { label: string; tone: BadgeTone; pulse?: boolean; showDot?: boolean }
> = {
  // WorkstreamStatus
  active: { label: "Active", tone: "sage", showDot: true },
  archived: { label: "Archived", tone: "stone", showDot: true },

  // AgentStatus
  idle: { label: "Idle", tone: "stone", showDot: true },
  running: { label: "Running", tone: "amber", pulse: true, showDot: true },
  done: { label: "Done", tone: "sage", showDot: true },
  error: { label: "Error", tone: "crimson", showDot: true },

  // AgentRole
  orchestrator: {
    label: "Orchestrator",
    tone: "role-orchestrator",
    showDot: false,
  },
  worker: { label: "Worker", tone: "role-worker", showDot: false },
};

export interface StatusBadgeProps {
  status: WorkstreamStatus | AgentStatus | AgentRole;
  className?: string;
}

export function StatusBadge({ status, className }: StatusBadgeProps) {
  const meta = STATUS_META[status];
  const dotClass = DOT_STYLES[meta.tone];

  return (
    <span
      data-slot="status-badge"
      data-status={status}
      className={cn(
        "inline-flex items-center gap-1.5 rounded-full border px-2.5 py-0.5 text-xs font-medium whitespace-nowrap shrink-0",
        TONE_STYLES[meta.tone],
        className
      )}
    >
      {meta.showDot && dotClass && (
        <span className="relative flex size-1.5" aria-hidden="true">
          {meta.pulse && (
            <span
              className={cn(
                "absolute inline-flex h-full w-full animate-ping rounded-full opacity-75",
                dotClass
              )}
            />
          )}
          <span
            className={cn("relative inline-flex size-1.5 rounded-full", dotClass)}
          />
        </span>
      )}
      {meta.label}
    </span>
  );
}
