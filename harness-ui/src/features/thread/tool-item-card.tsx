import { useState } from "react";
import {
  CheckCircle2,
  ChevronDown,
  ChevronRight,
  FileCode2,
  Loader2,
  Terminal,
  Wrench,
  XCircle,
} from "lucide-react";

import type { ThreadItem } from "@/lib/sse";
import { cn } from "@/lib/utils";

export interface ToolItemCardProps {
  item: ThreadItem;
}

function getKindMeta(kind: string) {
  switch (kind) {
    case "command_execution":
      return { label: "Command", Icon: Terminal };
    case "file_change":
      return { label: "File change", Icon: FileCode2 };
    default:
      return {
        label: kind.replace(/_/g, " "),
        Icon: Wrench,
      };
  }
}

export function ToolItemCard({ item }: ToolItemCardProps) {
  const [expanded, setExpanded] = useState(false);

  const { label, Icon } = getKindMeta(item.kind);
  const title = item.command?.trim() || item.text?.trim() || label;
  const output = item.output?.trimEnd();
  const hasOutput = Boolean(output);

  const status = item.status ?? "completed";
  const isRunning = status === "in_progress" || status === "running";
  const isFailed = status === "failed" || status === "error";

  return (
    <div
      data-slot="tool-item-card"
      className="overflow-hidden rounded-md border border-border bg-card/70 text-card-foreground"
    >
      <button
        type="button"
        onClick={() => hasOutput && setExpanded((prev) => !prev)}
        disabled={!hasOutput}
        aria-expanded={hasOutput ? expanded : undefined}
        className={cn(
          "flex w-full items-center gap-2.5 px-3 py-2 text-left text-xs transition-colors",
          hasOutput
            ? "cursor-pointer hover:bg-muted/60 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-inset focus-visible:ring-ring"
            : "cursor-default"
        )}
      >
        <Icon className="size-3.5 shrink-0 text-muted-foreground" />
        <span className="shrink-0 font-medium text-muted-foreground">
          {label}
        </span>
        <code className="min-w-0 flex-1 truncate font-mono text-xs text-foreground">
          {title}
        </code>

        <span className="flex shrink-0 items-center gap-1.5">
          {isRunning ? (
            <span className="inline-flex items-center gap-1 text-[11px] font-medium text-[var(--status-amber-fg)]">
              <Loader2 className="size-3 animate-spin" />
              Running
            </span>
          ) : isFailed ? (
            <span className="inline-flex items-center gap-1 text-[11px] font-medium text-[var(--status-crimson-fg)]">
              <XCircle className="size-3" />
              Failed
            </span>
          ) : (
            <span className="inline-flex items-center gap-1 text-[11px] font-medium text-[var(--status-sage-fg)]">
              <CheckCircle2 className="size-3" />
              Done
            </span>
          )}

          {hasOutput &&
            (expanded ? (
              <ChevronDown className="size-3.5 text-muted-foreground" />
            ) : (
              <ChevronRight className="size-3.5 text-muted-foreground" />
            ))}
        </span>
      </button>

      {hasOutput && expanded && (
        <div className="border-t border-border bg-muted/50">
          <pre className="max-h-72 overflow-auto px-3 py-2.5 font-mono text-xs leading-relaxed text-foreground whitespace-pre-wrap break-words">
            {output}
          </pre>
        </div>
      )}
    </div>
  );
}
