import { useState } from "react";
import {
  AlertCircle,
  Check,
  FileDiff,
  Loader2,
  ShieldAlert,
  ShieldCheck,
  Terminal,
  X,
} from "lucide-react";

import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import type { ApprovalDecision, ApprovalKind } from "@/lib/sse";
import { cn } from "@/lib/utils";

import type { ApprovalEntry } from "./types";

const KIND_META: Record<
  ApprovalKind,
  { label: string; Icon: typeof Terminal }
> = {
  command: { label: "Command", Icon: Terminal },
  file_change: { label: "File Change", Icon: FileDiff },
  permissions: { label: "Permissions", Icon: ShieldCheck },
};

export interface ApprovalRequestCardProps {
  approval: ApprovalEntry;
  onDecide: (requestId: string, decision: ApprovalDecision) => Promise<void>;
}

export function ApprovalRequestCard({
  approval,
  onDecide,
}: ApprovalRequestCardProps) {
  const [submitting, setSubmitting] = useState<ApprovalDecision | null>(null);
  const [error, setError] = useState<string | null>(null);

  const kindMeta = KIND_META[approval.kind] ?? {
    label: approval.kind,
    Icon: ShieldAlert,
  };
  const KindIcon = kindMeta.Icon;

  const isPending = approval.status === "pending";
  const isAccepted = approval.decision === "accept";

  async function handleDecision(decision: ApprovalDecision) {
    setSubmitting(decision);
    setError(null);
    try {
      await onDecide(approval.requestId, decision);
    } catch (err) {
      setError(
        err instanceof Error
          ? err.message
          : "Failed to submit approval decision."
      );
    } finally {
      setSubmitting(null);
    }
  }

  return (
    <div
      data-slot="approval-request-card"
      data-status={approval.status}
      className={cn(
        "min-w-0 max-w-full overflow-hidden rounded-lg border p-4 transition-colors",
        isPending
          ? "border-[var(--status-amber-border)] bg-[var(--status-amber-bg)]/45"
          : "border-border bg-card/70"
      )}
    >
      <div className="flex min-w-0 flex-wrap items-start justify-between gap-2">
        <div className="flex min-w-0 max-w-full flex-1 items-start gap-2">
          <ShieldAlert
            className={cn(
              "mt-0.5 size-4 shrink-0",
              isPending
                ? "text-[var(--status-amber-fg)]"
                : "text-muted-foreground"
            )}
          />
          <span className="min-w-0 flex-1 text-sm font-semibold text-foreground break-words [overflow-wrap:anywhere]">
            {approval.title}
          </span>
          <Badge variant="outline" className="shrink-0 gap-1 py-0 text-[11px]">
            <KindIcon className="size-3" />
            {kindMeta.label}
          </Badge>
        </div>

        {!isPending && (
          <span
            className={cn(
              "inline-flex shrink-0 items-center gap-1 rounded-full border px-2.5 py-0.5 text-xs font-medium",
              isAccepted
                ? "border-[var(--status-sage-border)] bg-[var(--status-sage-bg)] text-[var(--status-sage-fg)]"
                : "border-[var(--status-crimson-border)] bg-[var(--status-crimson-bg)] text-[var(--status-crimson-fg)]"
            )}
          >
            {isAccepted ? (
              <>
                <Check className="size-3" />
                Approved
              </>
            ) : (
              <>
                <X className="size-3" />
                Declined
              </>
            )}
          </span>
        )}
      </div>

      {approval.detail && (
        <pre className="mt-3 max-w-full overflow-x-auto rounded-md border border-border bg-card px-3 py-2 font-mono text-xs leading-relaxed text-foreground whitespace-pre-wrap break-all [overflow-wrap:anywhere]">
          {approval.detail}
        </pre>
      )}

      {error && (
        <div
          role="alert"
          className="mt-3 flex min-w-0 items-center gap-2 rounded-md border border-[var(--status-crimson-border)] bg-[var(--status-crimson-bg)] px-3 py-2 text-xs text-[var(--status-crimson-fg)]"
        >
          <AlertCircle className="size-3.5 shrink-0" />
          <span className="min-w-0 break-words [overflow-wrap:anywhere]">
            {error}
          </span>
        </div>
      )}

      {isPending && (
        <div className="mt-3.5 flex items-center gap-2">
          <Button
            type="button"
            size="sm"
            disabled={submitting !== null}
            onClick={() => void handleDecision("accept")}
          >
            {submitting === "accept" ? (
              <Loader2 className="size-3.5 animate-spin" />
            ) : (
              <Check className="size-3.5" />
            )}
            Approve
          </Button>
          <Button
            type="button"
            size="sm"
            variant="outline"
            disabled={submitting !== null}
            onClick={() => void handleDecision("decline")}
          >
            {submitting === "decline" ? (
              <Loader2 className="size-3.5 animate-spin" />
            ) : (
              <X className="size-3.5" />
            )}
            Decline
          </Button>
        </div>
      )}
    </div>
  );
}
