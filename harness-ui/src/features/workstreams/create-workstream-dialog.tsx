import { type FormEvent, useState } from "react";
import { useMutation, useQueryClient } from "@tanstack/react-query";
import { AlertCircle, FolderOpen, Loader2 } from "lucide-react";

import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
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
  pickDirectory,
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
  const [repoPath, setRepoPath] = useState("");
  const [validationError, setValidationError] = useState<string | null>(null);

  const mutation = useMutation({
    mutationFn: createWorkstream,
    onSuccess: async (data) => {
      await queryClient.invalidateQueries({ queryKey: workstreamsQueryKey });
      setName("");
      setRepoPath("");
      setValidationError(null);
      mutation.reset();
      pickMutation.reset();
      onOpenChange(false);
      onCreated?.(data);
    },
  });

  const pickMutation = useMutation({
    mutationFn: pickDirectory,
    onSuccess: (data) => {
      if (data.path) {
        setRepoPath(data.path);
        if (mutation.isError) {
          mutation.reset();
        }
      }
    },
  });

  const isBusy = mutation.isPending || pickMutation.isPending;

  function handleOpenChange(nextOpen: boolean) {
    if (!nextOpen && isBusy) {
      return;
    }
    if (!nextOpen) {
      setName("");
      setRepoPath("");
      setValidationError(null);
      mutation.reset();
      pickMutation.reset();
    }
    onOpenChange(nextOpen);
  }

  function handleSubmit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    const trimmedName = name.trim();
    if (!trimmedName) {
      setValidationError("Workstream name cannot be empty.");
      return;
    }
    const trimmedPath = repoPath.trim();
    if (!trimmedPath) {
      setValidationError("Folder path cannot be empty.");
      return;
    }
    setValidationError(null);
    pickMutation.reset();
    mutation.mutate({ name: trimmedName, repo_path: trimmedPath });
  }

  const activeError = mutation.error ?? pickMutation.error;
  const errorMessage =
    validationError ??
    (activeError
      ? activeError instanceof ApiError
        ? `Request failed (${activeError.status}): ${activeError.message}`
        : activeError.message
      : null);

  return (
    <Dialog open={open} onOpenChange={handleOpenChange}>
      <DialogContent>
        <form onSubmit={handleSubmit} className="flex flex-col gap-5" noValidate>
          <DialogHeader>
            <DialogTitle>New Workstream</DialogTitle>
          </DialogHeader>

          <div className="flex flex-col gap-4">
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
                disabled={isBusy}
                autoFocus
                autoComplete="off"
                aria-invalid={errorMessage ? true : undefined}
                aria-describedby={
                  errorMessage ? "workstream-form-error" : undefined
                }
              />
            </div>

            <div className="flex flex-col gap-2">
              <Label htmlFor="workstream-folder">Folder</Label>
              <div className="flex items-center gap-2">
                <Input
                  id="workstream-folder"
                  name="repo_path"
                  placeholder="/path/to/repo"
                  value={repoPath}
                  onChange={(event) => {
                    setRepoPath(event.target.value);
                    if (validationError) {
                      setValidationError(null);
                    }
                    if (mutation.isError) {
                      mutation.reset();
                    }
                    if (pickMutation.isError) {
                      pickMutation.reset();
                    }
                  }}
                  disabled={isBusy}
                  autoComplete="off"
                />
                <Button
                  type="button"
                  variant="outline"
                  onClick={() => {
                    setValidationError(null);
                    mutation.reset();
                    pickMutation.mutate();
                  }}
                  disabled={isBusy}
                >
                  {pickMutation.isPending ? (
                    <Loader2 className="size-4 animate-spin" />
                  ) : (
                    <FolderOpen className="size-4" />
                  )}
                  Browse
                </Button>
              </div>
            </div>

            {errorMessage && (
              <div
                id="workstream-form-error"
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
              disabled={isBusy}
            >
              Cancel
            </Button>
            <Button type="submit" disabled={isBusy}>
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
