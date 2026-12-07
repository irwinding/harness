import { type FormEvent, useState } from "react";
import { useMutation, useQueryClient } from "@tanstack/react-query";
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
import { ApiError } from "@/lib/api";

import {
  type CreateWorkstreamResponse,
  createWorkstream,
  workstreamsQueryKey,
} from "./api";

export interface CreateWorkstreamDialogProps {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  onCreated?: (response: CreateWorkstreamResponse) => void;
}

export function CreateWorkstreamDialog({
  open,
  onOpenChange,
  onCreated,
}: CreateWorkstreamDialogProps) {
  const queryClient = useQueryClient();
  const [name, setName] = useState("");
  const [validationError, setValidationError] = useState<string | null>(null);

  const mutation = useMutation({
    mutationFn: createWorkstream,
    onSuccess: async (data) => {
      await queryClient.invalidateQueries({ queryKey: workstreamsQueryKey });
      setName("");
      setValidationError(null);
      mutation.reset();
      onOpenChange(false);
      onCreated?.(data);
    },
  });

  function handleOpenChange(nextOpen: boolean) {
    if (!nextOpen && mutation.isPending) {
      return;
    }
    if (!nextOpen) {
      setName("");
      setValidationError(null);
      mutation.reset();
    }
    onOpenChange(nextOpen);
  }

  function handleSubmit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    const trimmed = name.trim();
    if (!trimmed) {
      setValidationError("Workstream name cannot be empty.");
      return;
    }
    setValidationError(null);
    mutation.mutate({ name: trimmed });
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
            <DialogTitle>New Workstream</DialogTitle>
            <DialogDescription>
              Create an isolated workspace with a dedicated orchestrator agent.
            </DialogDescription>
          </DialogHeader>

          <div className="flex flex-col gap-2">
            <Label htmlFor="workstream-name">Name</Label>
            <Input
              id="workstream-name"
              name="name"
              placeholder="e.g. Fix auth token refresh"
              value={name}
              onChange={(event) => {
                setName(event.target.value);
                if (validationError) {
                  setValidationError(null);
                }
                if (mutation.isError) {
                  mutation.reset();
                }
              }}
              disabled={mutation.isPending}
              autoFocus
              autoComplete="off"
              aria-invalid={errorMessage ? true : undefined}
              aria-describedby={
                errorMessage ? "workstream-name-error" : undefined
              }
            />

            {errorMessage && (
              <div
                id="workstream-name-error"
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
              {mutation.isPending ? "Creating..." : "Create Workstream"}
            </Button>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  );
}
