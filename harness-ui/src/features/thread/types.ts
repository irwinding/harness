import type { ApprovalDecision, ApprovalKind, ThreadItem } from "@/lib/sse";

export interface ApprovalEntry {
  requestId: string;
  agentId: string;
  threadId: string;
  kind: ApprovalKind;
  title: string;
  detail: string;
  status: "pending" | "resolved";
  decision?: ApprovalDecision;
}

export type TimelineEntry =
  | { type: "item"; item: ThreadItem }
  | { type: "approval"; approval: ApprovalEntry };

export interface TimelineTurn {
  id: string;
  status: string;
  entries: TimelineEntry[];
  errorMessage?: string;
}
