import { type FormEvent, useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { AlertCircle, Loader2 } from "lucide-react";

import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { workstreamsQueryOptions } from "@/features/workstreams/api";
import { ApiError } from "@/lib/api";

import {
  type Ticket,
  type TicketPriority,
  type TicketStatus,
  useCreateTicketMutation,
} from "./api";
import {
  TICKET_PRIORITY_OPTIONS,
  TICKET_STATUS_OPTIONS,
} from "./ticket-badges";

export interface CreateTicketDialogProps {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  onCreated?: (ticket: Ticket) => void;
}

export function CreateTicketDialog({
  open,
  onOpenChange,
  onCreated,
}: CreateTicketDialogProps) {
  const [title, setTitle] = useState("");
  const [status, setStatus] = useState<TicketStatus>("todo");
  const [priority, setPriority] = useState<TicketPriority>("medium");
  const [workstreamId, setWorkstreamId] = useState("");
  const [validationError, setValidationError] = useState<string | null>(null);

  const workstreamsQuery = useQuery(workstreamsQueryOptions());
  const mutation = useCreateTicketMutation();

  function resetForm() {
    setTitle("");
    setStatus("todo");
    setPriority("medium");
    setWorkstreamId("");
    setValidationError(null);
    mutation.reset();
  }

  function handleOpenChange(nextOpen: boolean) {
    if (!nextOpen && mutation.isPending) {
      return;
    }
    if (!nextOpen) {
      resetForm();
    }
    onOpenChange(nextOpen);
  }

  function handleSubmit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    const trimmed = title.trim();
    if (!trimmed) {
      setValidationError("Ticket title cannot be empty.");
      return;
    }
    setValidationError(null);
    mutation.mutate(
      {
        title: trimmed,
        status,
        priority,
        workstream_id: workstreamId || null,
        description_md: "",
      },
      {
        onSuccess: (created) => {
          resetForm();
          onOpenChange(false);
          onCreated?.(created);
        },
      }
    );
  }

  const errorMessage =
    validationError ??
    (mutation.error
      ? mutation.error instanceof ApiError
        ? `Request failed (${mutation.error.status}): ${mutation.error.message}`
        : mutation.error.message
      : null);

  return (
    <Dialog open={open} onOpenChange={handleOpenChange}>
      <DialogContent>
        <form onSubmit={handleSubmit} className="flex flex-col gap-5" noValidate>
          <DialogHeader>
            <DialogTitle>New Ticket</DialogTitle>
            <DialogDescription>
              Create a local-first Markdown ticket and open its spec editor.
            </DialogDescription>
          </DialogHeader>

          <div className="flex flex-col gap-4">
            <div className="flex flex-col gap-2">
              <Label htmlFor="ticket-title">Title</Label>
              <Input
                id="ticket-title"
                name="title"
                placeholder="e.g. Add local-first Markdown spec editor"
                value={title}
                onChange={(event) => {
                  setTitle(event.target.value);
                  if (validationError) setValidationError(null);
                  if (mutation.isError) mutation.reset();
                }}
                disabled={mutation.isPending}
                autoFocus
                autoComplete="off"
                aria-invalid={errorMessage ? true : undefined}
              />
            </div>

            <div className="grid grid-cols-2 gap-3">
              <div className="flex flex-col gap-1.5">
                <Label htmlFor="ticket-status">Status</Label>
                <select
                  id="ticket-status"
                  value={status}
                  onChange={(e) => setStatus(e.target.value as TicketStatus)}
                  disabled={mutation.isPending}
                  className="h-9 w-full rounded-md border border-input bg-background px-2.5 text-sm text-foreground outline-none focus-visible:border-ring focus-visible:ring-2 focus-visible:ring-ring/30"
                >
                  {TICKET_STATUS_OPTIONS.map((opt) => (
                    <option key={opt.value} value={opt.value}>
                      {opt.label}
                    </option>
                  ))}
                </select>
              </div>

              <div className="flex flex-col gap-1.5">
                <Label htmlFor="ticket-priority">Priority</Label>
                <select
                  id="ticket-priority"
                  value={priority}
                  onChange={(e) =>
                    setPriority(e.target.value as TicketPriority)
                  }
                  disabled={mutation.isPending}
                  className="h-9 w-full rounded-md border border-input bg-background px-2.5 text-sm text-foreground outline-none focus-visible:border-ring focus-visible:ring-2 focus-visible:ring-ring/30"
                >
                  {TICKET_PRIORITY_OPTIONS.map((opt) => (
                    <option key={opt.value} value={opt.value}>
                      {opt.label}
                    </option>
                  ))}
                </select>
              </div>
            </div>

            <div className="flex flex-col gap-1.5">
              <Label htmlFor="ticket-workstream">Workstream (optional)</Label>
              <select
                id="ticket-workstream"
                value={workstreamId}
                onChange={(e) => setWorkstreamId(e.target.value)}
                disabled={mutation.isPending}
                className="h-9 w-full rounded-md border border-input bg-background px-2.5 text-sm text-foreground outline-none focus-visible:border-ring focus-visible:ring-2 focus-visible:ring-ring/30"
              >
                <option value="">No workstream</option>
                {(workstreamsQuery.data ?? []).map((ws) => (
                  <option key={ws.id} value={ws.id}>
                    {ws.name}
                  </option>
                ))}
              </select>
            </div>

            {errorMessage && (
              <div
                role="alert"
                className="flex items-start gap-2 rounded-md border border-[var(--status-crimson-border)] bg-[var(--status-crimson-bg)] px-3 py-2 text-xs text-[var(--status-crimson-fg)]"
              >
                <AlertCircle className="mt-0.5 size-3.5 shrink-0" />
                <span>{errorMessage}</span>
              </div>
            )}
          </div>

          <DialogFooter>
            <Button
              type="button"
              variant="outline"
              onClick={() => handleOpenChange(false)}
              disabled={mutation.isPending}
            >
              Cancel
            </Button>
            <Button type="submit" disabled={mutation.isPending}>
              {mutation.isPending && (
                <Loader2 className="size-4 animate-spin" />
              )}
              {mutation.isPending ? "Creating..." : "Create Ticket"}
            </Button>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  );
}
