import { useCallback, useEffect, useState } from "react";
import { createFileRoute, Link, useNavigate } from "@tanstack/react-router";
import { ArrowLeft } from "lucide-react";

import {
  type TicketPriority,
  type TicketStatus,
  useCreateTicketMutation,
} from "@/features/tickets/api";
import { SpecEditor } from "@/features/tickets/spec-editor";
import {
  TICKET_PRIORITY_OPTIONS,
  TICKET_STATUS_OPTIONS,
} from "@/features/tickets/ticket-badges";
import { ApiError } from "@/lib/api";

export const Route = createFileRoute("/tickets/new")({
  component: NewTicketPage,
});

function NewTicketPage() {
  const navigate = useNavigate();
  const createMutation = useCreateTicketMutation();

  const [title, setTitle] = useState("");
  const [status, setStatus] = useState<TicketStatus>("todo");
  const [priority, setPriority] = useState<TicketPriority>("medium");
  const [description, setDescription] = useState("");
  const [saveError, setSaveError] = useState<string | null>(null);

  const hasContent = title.trim().length > 0 || description.trim().length > 0;

  const handleSave = useCallback(() => {
    if (createMutation.isPending) return;
    const trimmedTitle = title.trim();
    if (!trimmedTitle) {
      setSaveError("Ticket title cannot be empty.");
      return;
    }
    setSaveError(null);
    createMutation.mutate(
      {
        title: trimmedTitle,
        status,
        priority,
        description_md: description,
      },
      {
        onSuccess: (created) => {
          void navigate({
            to: "/tickets/$ticketId",
            params: { ticketId: created.id },
            replace: true,
          });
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
  }, [title, status, priority, description, createMutation, navigate]);

  // Global Cmd+S / Ctrl+S shortcut
  useEffect(() => {
    function onKeyDown(event: KeyboardEvent) {
      if ((event.metaKey || event.ctrlKey) && event.key.toLowerCase() === "s") {
        event.preventDefault();
        handleSave();
      }
    }
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [handleSave]);

  return (
    <div className="flex flex-col gap-5">
      {/* Breadcrumb */}
      <div className="flex flex-wrap items-center gap-2.5">
        <Link
          to="/tickets"
          className="inline-flex items-center gap-1.5 text-xs font-medium text-muted-foreground transition-colors hover:text-foreground"
        >
          <ArrowLeft className="size-3.5" />
          Tickets
        </Link>
        <span className="text-muted-foreground/50">/</span>
        <span className="text-xs font-medium text-foreground">New ticket</span>
      </div>

      {/* Auto-focused borderless title */}
      <input
        type="text"
        aria-label="Ticket title"
        value={title}
        onChange={(e) => {
          setTitle(e.target.value);
          if (saveError) setSaveError(null);
        }}
        onKeyDown={(e) => {
          if (e.key === "Enter") {
            e.preventDefault();
            handleSave();
          }
        }}
        placeholder="Ticket title"
        autoFocus
        autoComplete="off"
        className="w-full rounded-md border border-transparent bg-transparent px-1 py-1 text-2xl font-semibold tracking-tight text-foreground outline-none transition-colors hover:border-border focus:border-ring focus:bg-card"
      />

      {/* Metadata dropdowns */}
      <div className="flex flex-wrap items-center gap-3">
        <label className="flex items-center gap-2 text-xs text-muted-foreground">
          <span>Status</span>
          <select
            aria-label="Ticket status"
            value={status}
            onChange={(e) => setStatus(e.target.value as TicketStatus)}
            disabled={createMutation.isPending}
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
            value={priority}
            onChange={(e) => setPriority(e.target.value as TicketPriority)}
            disabled={createMutation.isPending}
            className="h-8 rounded-md border border-border bg-card px-2.5 text-xs font-medium text-foreground outline-none focus-visible:ring-2 focus-visible:ring-ring/40"
          >
            {TICKET_PRIORITY_OPTIONS.map((opt) => (
              <option key={opt.value} value={opt.value}>
                {opt.label}
              </option>
            ))}
          </select>
        </label>
      </div>

      {/* TipTap + Markdown Spec Editor */}
      <SpecEditor
        ticketKey="new-ticket"
        value={description}
        onChange={setDescription}
        onSave={handleSave}
        isDirty={hasContent}
        isSaving={createMutation.isPending}
        saveError={saveError}
      />
    </div>
  );
}
