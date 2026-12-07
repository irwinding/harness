import { useCallback, useEffect, useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { createFileRoute, Link, useNavigate } from "@tanstack/react-router";
import {
  AlertCircle,
  ArrowLeft,
  FileText,
  Loader2,
  Trash2,
} from "lucide-react";

import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import {
  type TicketPriority,
  type TicketStatus,
  ticketQueryOptions,
  useDeleteTicketMutation,
  useUpdateTicketMutation,
} from "@/features/tickets/api";
import { SpecEditor } from "@/features/tickets/spec-editor";
import {
  TICKET_PRIORITY_OPTIONS,
  TICKET_STATUS_OPTIONS,
} from "@/features/tickets/ticket-badges";
import { workstreamsQueryOptions } from "@/features/workstreams/api";
import { ApiError } from "@/lib/api";

export const Route = createFileRoute("/tickets/$ticketId")({
  component: TicketDetailPage,
});

function TicketDetailPage() {
  const { ticketId } = Route.useParams();
  const navigate = useNavigate();

  const ticketQuery = useQuery(ticketQueryOptions(ticketId));
  const workstreamsQuery = useQuery(workstreamsQueryOptions());
  const updateMutation = useUpdateTicketMutation(ticketId);
  const deleteMutation = useDeleteTicketMutation();

  const [draftTitle, setDraftTitle] = useState("");
  const [draftDescription, setDraftDescription] = useState("");
  const [loadedTicketId, setLoadedTicketId] = useState<string | null>(null);
  const [deleteOpen, setDeleteOpen] = useState(false);
  const [saveError, setSaveError] = useState<string | null>(null);

  const ticket = ticketQuery.data;

  // Hydrate draft state when navigating to a ticket for the first time
  useEffect(() => {
    if (ticket && loadedTicketId !== ticket.id) {
      setDraftTitle(ticket.title);
      setDraftDescription(ticket.description_md);
      setLoadedTicketId(ticket.id);
      setSaveError(null);
    }
  }, [ticket, loadedTicketId]);

  const isDirty =
    !!ticket &&
    loadedTicketId === ticket.id &&
    (draftTitle.trim() !== ticket.title ||
      draftDescription !== ticket.description_md);

  const handleSave = useCallback(() => {
    if (!ticket || updateMutation.isPending) return;
    const trimmedTitle = draftTitle.trim();
    if (!trimmedTitle) {
      setSaveError("Ticket title cannot be empty.");
      return;
    }
    setSaveError(null);
    updateMutation.mutate(
      {
        title: trimmedTitle,
        description_md: draftDescription,
      },
      {
        onSuccess: (updated) => {
          setDraftTitle(updated.title);
          setDraftDescription(updated.description_md);
        },
        onError: (err) => {
          setSaveError(
            err instanceof ApiError
              ? `Save failed (${err.status}): ${err.message}`
              : err.message
          );
        },
      }
    );
  }, [ticket, draftTitle, draftDescription, updateMutation]);

  // Global Cmd+S / Ctrl+S shortcut
  useEffect(() => {
    function onKeyDown(event: KeyboardEvent) {
      if ((event.metaKey || event.ctrlKey) && event.key.toLowerCase() === "s") {
        event.preventDefault();
        if (isDirty) {
          handleSave();
        }
      }
    }
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [isDirty, handleSave]);

  function handleMetadataUpdate(patch: {
    status?: TicketStatus;
    priority?: TicketPriority;
    workstream_id?: string | null;
  }) {
    setSaveError(null);
    updateMutation.mutate(patch, {
      onError: (err) => {
        setSaveError(
          err instanceof ApiError
            ? `Update failed (${err.status}): ${err.message}`
            : err.message
        );
      },
    });
  }

  function handleDeleteConfirm() {
    deleteMutation.mutate(ticketId, {
      onSuccess: () => {
        setDeleteOpen(false);
        void navigate({ to: "/tickets" });
      },
    });
  }

  if (ticketQuery.isPending) {
    return (
      <div className="flex flex-col gap-4" aria-busy="true">
        <div className="h-5 w-24 animate-pulse rounded bg-muted" />
        <div className="h-9 w-2/3 animate-pulse rounded bg-muted" />
        <div className="h-96 w-full animate-pulse rounded-lg border border-border bg-card" />
      </div>
    );
  }

  if (ticketQuery.isError || !ticket) {
    const isNotFound =
      ticketQuery.error instanceof ApiError && ticketQuery.error.status === 404;
    return (
      <div className="flex flex-col gap-4">
        <Link
          to="/tickets"
          className="inline-flex w-fit items-center gap-1.5 text-xs font-medium text-muted-foreground transition-colors hover:text-foreground"
        >
          <ArrowLeft className="size-3.5" />
          Back to Tickets
        </Link>
        <div className="flex items-center gap-2 rounded-lg border border-[var(--status-crimson-border)] bg-[var(--status-crimson-bg)] p-4 text-sm text-[var(--status-crimson-fg)]">
          <AlertCircle className="size-4 shrink-0" />
          <span>
            {isNotFound ? "Ticket not found." : "Failed to load ticket."}
          </span>
        </div>
      </div>
    );
  }

  return (
    <div className="flex flex-col gap-5">
      {/* Breadcrumb + key + file path + delete */}
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div className="flex flex-wrap items-center gap-2.5">
          <Link
            to="/tickets"
            className="inline-flex items-center gap-1.5 text-xs font-medium text-muted-foreground transition-colors hover:text-foreground"
          >
            <ArrowLeft className="size-3.5" />
            Tickets
          </Link>
          <span className="text-muted-foreground/50">/</span>
          <span className="font-mono text-xs font-semibold text-foreground">
            {ticket.key}
          </span>
          <span
            title="Local Markdown file path"
            className="inline-flex items-center gap-1 rounded-md border border-border bg-muted/60 px-2 py-0.5 font-mono text-[11px] text-muted-foreground"
          >
            <FileText className="size-3" />
            {ticket.file_path}
          </span>
        </div>

        <Button
          type="button"
          variant="ghost"
          size="sm"
          onClick={() => setDeleteOpen(true)}
          className="text-muted-foreground hover:text-destructive"
        >
          <Trash2 className="size-3.5" />
          Delete
        </Button>
      </div>

      {/* Editable title */}
      <input
        type="text"
        aria-label="Ticket title"
        value={draftTitle}
        onChange={(e) => setDraftTitle(e.target.value)}
        onKeyDown={(e) => {
          if (e.key === "Enter") {
            e.preventDefault();
            handleSave();
          }
        }}
        placeholder="Ticket title"
        className="w-full rounded-md border border-transparent bg-transparent px-1 py-1 text-2xl font-semibold tracking-tight text-foreground outline-none transition-colors hover:border-border focus:border-ring focus:bg-card"
      />

      {/* Metadata dropdowns */}
      <div className="flex flex-wrap items-center gap-3">
        <label className="flex items-center gap-2 text-xs text-muted-foreground">
          <span>Status</span>
          <select
            aria-label="Ticket status"
            value={ticket.status}
            onChange={(e) =>
              handleMetadataUpdate({ status: e.target.value as TicketStatus })
            }
            className="h-8 rounded-md border border-border bg-card px-2.5 text-xs font-medium text-foreground outline-none focus-visible:ring-2 focus-visible:ring-ring/40"
          >
            {TICKET_STATUS_OPTIONS.map((opt) => (
              <option key={opt.value} value={opt.value}>
                {opt.label}
              </option>
            ))}
          </select>
        </label>

        <label className="flex items-center gap-2 text-xs text-muted-foreground">
          <span>Priority</span>
          <select
            aria-label="Ticket priority"
            value={ticket.priority}
            onChange={(e) =>
              handleMetadataUpdate({
                priority: e.target.value as TicketPriority,
              })
            }
            className="h-8 rounded-md border border-border bg-card px-2.5 text-xs font-medium text-foreground outline-none focus-visible:ring-2 focus-visible:ring-ring/40"
          >
            {TICKET_PRIORITY_OPTIONS.map((opt) => (
              <option key={opt.value} value={opt.value}>
                {opt.label}
              </option>
            ))}
          </select>
        </label>

        <label className="flex items-center gap-2 text-xs text-muted-foreground">
          <span>Workstream</span>
          <select
            aria-label="Linked workstream"
            value={ticket.workstream_id ?? ""}
            onChange={(e) =>
              handleMetadataUpdate({
                workstream_id: e.target.value || null,
              })
            }
            className="h-8 max-w-[220px] rounded-md border border-border bg-card px-2.5 text-xs font-medium text-foreground outline-none focus-visible:ring-2 focus-visible:ring-ring/40"
          >
            <option value="">No workstream</option>
            {(workstreamsQuery.data ?? []).map((ws) => (
              <option key={ws.id} value={ws.id}>
                {ws.name}
              </option>
            ))}
          </select>
        </label>
      </div>

      {/* TipTap + Markdown Spec Editor */}
      {loadedTicketId === ticket.id && (
        <SpecEditor
          key={ticket.id}
          ticketKey={ticket.key}
          value={draftDescription}
          onChange={setDraftDescription}
          onSave={handleSave}
          isDirty={isDirty}
          isSaving={updateMutation.isPending}
          saveError={saveError}
        />
      )}

      {/* Delete confirmation dialog */}
      <Dialog open={deleteOpen} onOpenChange={setDeleteOpen}>
        <DialogContent>
          <DialogHeader>
            <DialogTitle>Delete {ticket.key}?</DialogTitle>
            <DialogDescription>
              This permanently removes the ticket from SQLite and deletes{" "}
              <code className="rounded bg-muted px-1 py-0.5 text-xs">
                {ticket.file_path}
              </code>{" "}
              from disk.
            </DialogDescription>
          </DialogHeader>
          <DialogFooter>
            <Button
              type="button"
              variant="outline"
              onClick={() => setDeleteOpen(false)}
              disabled={deleteMutation.isPending}
            >
              Cancel
            </Button>
            <Button
              type="button"
              variant="destructive"
              onClick={handleDeleteConfirm}
              disabled={deleteMutation.isPending}
            >
              {deleteMutation.isPending && (
                <Loader2 className="size-4 animate-spin" />
              )}
              Delete Ticket
            </Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>
    </div>
  );
}
