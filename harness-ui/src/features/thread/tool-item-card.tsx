import { useState } from "react";
import {
  Brain,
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
    case "reasoning":
      return { label: "Reasoning", Icon: Brain };
    case "mcp_tool_call":
    case "dynamic_tool_call":
      return { label: "Tool", Icon: Wrench };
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
  const isReasoning = item.kind === "reasoning";
  const firstLine = item.text
    ?.split("\n")
    .map((line) => line.trim())
    .find((line) => line.length > 0);
  const title = isReasoning
    ? firstLine || label
    : item.command?.trim() || firstLine || label;

  const output = item.output?.trimEnd();
  const textBody = isReasoning ? item.text?.trim() : undefined;
  const detailBody = output || textBody;
  const hasDetail = Boolean(detailBody);

  const status = item.status ?? "completed";
  const isRunning = status === "in_progress" || status === "running";
  const isFailed = status === "failed" || status === "error";

  return (
    <div
      data-slot="tool-item-card"
      className="min-w-0 max-w-full overflow-hidden rounded-md border border-border bg-card/70 text-card-foreground"
    >
      <button
        type="button"
        onClick={() => hasDetail && setExpanded((prev) => !prev)}
        disabled={!hasDetail}
        aria-expanded={hasDetail ? expanded : undefined}
        className={cn(
          "flex w-full min-w-0 items-center gap-2.5 px-3 py-2 text-left text-xs transition-colors",
          hasDetail
            ? "cursor-pointer hover:bg-muted/60 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-inset focus-visible:ring-ring"
            : "cursor-default"
        )}
      >
        <Icon className="size-3.5 shrink-0 text-muted-foreground" />
        <span className="shrink-0 font-medium text-muted-foreground">
          {label}
        </span>
        {isReasoning ? (
          <span className="min-w-0 flex-1 truncate text-xs text-foreground">
            {title}
          </span>
        ) : (
          <code className="min-w-0 flex-1 truncate font-mono text-xs text-foreground">
            {title}
          </code>
        )}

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

          {hasDetail &&
            (expanded ? (
              <ChevronDown className="size-3.5 text-muted-foreground" />
            ) : (
              <ChevronRight className="size-3.5 text-muted-foreground" />
            ))}
        </span>
      </button>

      {hasDetail && expanded && (
        <div className="border-t border-border bg-muted/50">
          {isReasoning && !output ? (
            <div className="max-h-72 max-w-full overflow-auto px-3 py-2.5 text-xs leading-relaxed text-muted-foreground whitespace-pre-wrap break-words [overflow-wrap:anywhere]">
              {detailBody}
            </div>
          ) : (
            <pre className="max-h-72 max-w-full overflow-auto px-3 py-2.5 font-mono text-xs leading-relaxed text-foreground whitespace-pre-wrap break-words [overflow-wrap:anywhere]">
              {detailBody}
            </pre>
          )}
        </div>
      )}
    </div>
  );
}
