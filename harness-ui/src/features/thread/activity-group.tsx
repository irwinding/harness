import { useState } from "react";
import {
  Brain,
  ChevronDown,
  ChevronRight,
  FileCode2,
  Layers,
  Loader2,
  Terminal,
  Wrench,
  XCircle,
} from "lucide-react";

import { ToolItemCard } from "@/features/thread/tool-item-card";
import type { ApprovalEntry, TimelineEntry } from "@/features/thread/types";
import type { ThreadItem } from "@/lib/sse";

export type GroupedTurnBlock =
  | { type: "approval"; approval: ApprovalEntry }
  | { type: "message"; item: ThreadItem }
  | { type: "activity"; key: string; items: ThreadItem[] };

export function isActivityItem(item: ThreadItem): boolean {
  return item.kind !== "user_message" && item.kind !== "agent_message";
}

export function groupTurnEntries(entries: TimelineEntry[]): GroupedTurnBlock[] {
  const blocks: GroupedTurnBlock[] = [];
  let currentActivity: ThreadItem[] = [];

  function flushActivity() {
    if (currentActivity.length === 0) return;
    blocks.push({
      type: "activity",
      key: `activity-${currentActivity[0].id}`,
      items: currentActivity,
    });
    currentActivity = [];
  }

  for (const entry of entries) {
    if (entry.type === "approval") {
      flushActivity();
      blocks.push({ type: "approval", approval: entry.approval });
      continue;
    }

    if (isActivityItem(entry.item)) {
      currentActivity.push(entry.item);
    } else {
      flushActivity();
      blocks.push({ type: "message", item: entry.item });
    }
  }

  flushActivity();
  return blocks;
}

function isItemRunning(item: ThreadItem): boolean {
  return item.status === "in_progress" || item.status === "running";
}

function isItemFailed(item: ThreadItem): boolean {
  return item.status === "failed" || item.status === "error";
}

function formatRunningLabel(item: ThreadItem): string {
  const cmd = item.command?.trim();
  const firstLine = item.text
    ?.split("\n")
    .map((s) => s.trim())
    .find(Boolean);

  switch (item.kind) {
    case "command_execution":
      return cmd ? `Running ${cmd}` : "Running command";
    case "file_change":
      return firstLine ? `Updating ${firstLine}` : "Updating files";
    case "reasoning":
      return "Reasoning";
    case "mcp_tool_call":
    case "dynamic_tool_call":
      return cmd ? `Calling ${cmd}` : "Running tool";
    default:
      return cmd || firstLine || `Running ${item.kind.replace(/_/g, " ")}`;
  }
}

function formatSingleDoneLabel(item: ThreadItem): string {
  const cmd = item.command?.trim();
  const firstLine = item.text
    ?.split("\n")
    .map((s) => s.trim())
    .find(Boolean);

  switch (item.kind) {
    case "command_execution":
      return cmd ? `Command · ${cmd}` : "Command";
    case "file_change":
      return firstLine ? `File change · ${firstLine}` : "File change";
    case "reasoning":
      return firstLine ? `Reasoning · ${firstLine}` : "Reasoning";
    case "mcp_tool_call":
    case "dynamic_tool_call":
      return cmd ? `Tool · ${cmd}` : "Tool call";
    default: {
      const label = item.kind.replace(/_/g, " ");
      return cmd || firstLine ? `${label} · ${cmd || firstLine}` : label;
    }
  }
}

function formatBreakdown(items: ThreadItem[]): string {
  const counts: Array<{ key: string; singular: string; plural: string; count: number }> = [];
  const byKey = new Map<string, number>();

  function bump(key: string, singular: string, plural: string) {
    const idx = byKey.get(key);
    if (idx !== undefined) {
      counts[idx].count += 1;
    } else {
      byKey.set(key, counts.length);
      counts.push({ key, singular, plural, count: 1 });
    }
  }

  for (const item of items) {
    switch (item.kind) {
      case "command_execution":
        bump("command", "command", "commands");
        break;
      case "file_change":
        bump("file_change", "file change", "file changes");
        break;
      case "reasoning":
        bump("reasoning", "reasoning", "reasoning");
        break;
      case "mcp_tool_call":
      case "dynamic_tool_call":
        bump("tool", "tool call", "tool calls");
        break;
      default: {
        const label = item.kind.replace(/_/g, " ");
        bump(label, label, `${label}s`);
        break;
      }
    }
  }

  return counts
    .map((c) => `${c.count} ${c.count === 1 ? c.singular : c.plural}`)
    .join(", ");
}

function getSingleIcon(kind: string) {
  switch (kind) {
    case "command_execution":
      return Terminal;
    case "file_change":
      return FileCode2;
    case "reasoning":
      return Brain;
    case "mcp_tool_call":
    case "dynamic_tool_call":
      return Wrench;
    default:
      return Layers;
  }
}

export interface ActivityGroupProps {
  items: ThreadItem[];
}

export function ActivityGroup({ items }: ActivityGroupProps) {
  const [expanded, setExpanded] = useState(false);

  if (items.length === 0) return null;

  const runningItem = [...items].reverse().find(isItemRunning);
  const hasFailed = items.some(isItemFailed);

  const summary = runningItem
    ? items.length > 1
      ? `${formatRunningLabel(runningItem)} · ${items.length} steps`
      : formatRunningLabel(runningItem)
    : items.length === 1
      ? formatSingleDoneLabel(items[0])
      : `${items.length} steps · ${formatBreakdown(items)}`;

  const IdleIcon = items.length === 1 ? getSingleIcon(items[0].kind) : Layers;

  return (
    <div data-slot="activity-group" className="flex min-w-0 max-w-full flex-col">
      <button
        type="button"
        onClick={() => setExpanded((prev) => !prev)}
        aria-expanded={expanded}
        className="flex w-full min-w-0 items-center gap-2 rounded-md border border-border/80 bg-card/50 px-3 py-1.5 text-left text-xs text-muted-foreground transition-colors hover:bg-muted/60 hover:text-foreground focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring cursor-pointer"
      >
        {runningItem ? (
          <Loader2 className="size-3.5 shrink-0 animate-spin text-[var(--status-amber-fg)]" />
        ) : hasFailed ? (
          <XCircle className="size-3.5 shrink-0 text-[var(--status-crimson-fg)]" />
        ) : (
          <IdleIcon className="size-3.5 shrink-0 text-muted-foreground" />
        )}

        <span className="min-w-0 flex-1 truncate">{summary}</span>

        {expanded ? (
          <ChevronDown className="size-3.5 shrink-0 text-muted-foreground" />
        ) : (
          <ChevronRight className="size-3.5 shrink-0 text-muted-foreground" />
        )}
      </button>

      {expanded && (
        <div className="mt-1.5 ml-3 flex min-w-0 flex-col gap-1.5 border-l border-border pl-3">
          {items.map((item) => (
            <ToolItemCard key={item.id} item={item} />
          ))}
        </div>
      )}
    </div>
  );
}
