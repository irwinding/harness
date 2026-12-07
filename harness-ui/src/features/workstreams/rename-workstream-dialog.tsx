import { type FormEvent, useEffect, useRef, useState } from "react";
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
  type Workstream,
  updateWorkstream,
  workstreamsQueryKey,
} from "./api";

export interface RenameWorkstreamDialogProps {
  workstream: Workstream | null;
  open: boolean;
  onOpenChange: (open: boolean) => void;
  onRenamed?: (workstream: Workstream) => void;
}

export function RenameWorkstreamDialog({
  workstream,
  open,
  onOpenChange,
  onRenamed,
}: RenameWorkstreamDialogProps) {
  const queryClient = useQueryClient();
  const [name, setName] = useState("");
  const [validationError, setValidationError] = useState<string | null>(null);
  const inputRef = useRef<HTMLInputElement | null>(null);

  const mutation = useMutation({
    mutationFn: ({ id, nextName }: { id: string; nextName: string }) =>
      updateWorkstream(id, { name: nextName }),
    onSuccess: async (updated) => {
      await queryClient.invalidateQueries({ queryKey: workstreamsQueryKey });
      setValidationError(null);
      mutation.reset();
      onOpenChange(false);
      onRenamed?.(updated);
    },
  });

  useEffect(() => {
    if (open && workstream) {
      setName(workstream.name);
      setValidationError(null);
      mutation.reset();
      requestAnimationFrame(() => {
        inputRef.current?.select();
      });
    }
    // Only reset form state when opening or switching target workstream
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [open, workstream?.id]);

  function handleOpenChange(nextOpen: boolean) {
    if (!nextOpen && mutation.isPending) {
      return;
    }
    if (!nextOpen) {
      setValidationError(null);
      mutation.reset();
    }
    onOpenChange(nextOpen);
  }

  function handleSubmit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    if (!workstream) {
      return;
    }
    const trimmed = name.trim();
    if (!trimmed) {
      setValidationError("Workstream name cannot be empty.");
      return;
    }
    if (trimmed === workstream.name) {
      onOpenChange(false);
      return;
    }
    setValidationError(null);
    mutation.mutate({ id: workstream.id, nextName: trimmed });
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
            <DialogTitle>Rename Workstream</DialogTitle>
            <DialogDescription>
              Update the display name for this workstream.
            </DialogDescription>
          </DialogHeader>

          <div className="flex flex-col gap-2">
            <Label htmlFor="rename-workstream-name">Name</Label>
            <Input
              ref={inputRef}
              id="rename-workstream-name"
              name="name"
              placeholder="Workstream name"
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
                errorMessage ? "rename-workstream-name-error" : undefined
              }
            />

            {errorMessage && (
              <div
                id="rename-workstream-name-error"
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
              {mutation.isPending ? "Saving..." : "Save"}
            </Button>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  );
}
