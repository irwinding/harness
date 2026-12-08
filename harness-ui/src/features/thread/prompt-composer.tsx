import * as React from "react";
import { useQuery } from "@tanstack/react-query";
import { AlertCircle, ArrowUp, Folder, Loader2 } from "lucide-react";

import { Button } from "@/components/ui/button";
import {
  modelsQueryOptions,
  type StartAgentTurnRequest,
} from "@/features/agents/api";
import { ModelEffortPicker } from "@/features/thread/model-effort-picker";
import { cn } from "@/lib/utils";

const MODEL_STORAGE_KEY = "harness.selectedModel";
const EFFORT_STORAGE_KEY = "harness.selectedEffort";

function readStoredValue(key: string): string | null {
  try {
    return window.localStorage.getItem(key);
  } catch {
    return null;
  }
}

function writeStoredValue(key: string, value: string): void {
  try {
    window.localStorage.setItem(key, value);
  } catch {
    // Ignore storage errors in restricted environments.
  }
}

function getFolderBasename(repoPath: string): string {
  const trimmed = repoPath.replace(/\/+$/, "");
  if (!trimmed) {
    return "/";
  }
  const lastSlash = trimmed.lastIndexOf("/");
  return lastSlash >= 0 ? trimmed.slice(lastSlash + 1) : trimmed;
}

export interface PromptComposerProps {
  disabled?: boolean;
  isRunning?: boolean;
  isSubmitting?: boolean;
  error?: string | null;
  repoPath?: string | null;
  onClearError?: () => void;
  onSubmit: (request: StartAgentTurnRequest) => Promise<void>;
}

export function PromptComposer({
  disabled = false,
  isRunning = false,
  isSubmitting = false,
  error = null,
  repoPath = null,
  onClearError,
  onSubmit,
}: PromptComposerProps) {
  const [value, setValue] = React.useState("");
  const [selectedModel, setSelectedModel] = React.useState<string>(() => {
    return readStoredValue(MODEL_STORAGE_KEY) ?? "";
  });
  const [selectedEffort, setSelectedEffort] = React.useState<string>(() => {
    return readStoredValue(EFFORT_STORAGE_KEY) ?? "";
  });
  const textareaRef = React.useRef<HTMLTextAreaElement | null>(null);

  const modelsQuery = useQuery(modelsQueryOptions());
  const models = modelsQuery.data ?? [];

  const activeModel = React.useMemo(() => {
    if (models.length === 0) return null;
    const match = models.find((m) => m.id === selectedModel);
    if (match) return match;
    return models.find((m) => m.is_default) ?? models[0];
  }, [models, selectedModel]);

  const supportedEfforts = activeModel?.supported_reasoning_efforts ?? [];

  const activeEffort = React.useMemo(() => {
    if (supportedEfforts.length === 0) return "";
    if (selectedEffort && supportedEfforts.includes(selectedEffort)) {
      return selectedEffort;
    }
    if (supportedEfforts.includes("high")) {
      return "high";
    }
    return supportedEfforts[0];
  }, [supportedEfforts, selectedEffort]);

  React.useEffect(() => {
    if (activeModel && activeModel.id !== selectedModel) {
      setSelectedModel(activeModel.id);
      writeStoredValue(MODEL_STORAGE_KEY, activeModel.id);
    }
  }, [activeModel, selectedModel]);

  React.useEffect(() => {
    if (activeEffort && activeEffort !== selectedEffort) {
      setSelectedEffort(activeEffort);
      writeStoredValue(EFFORT_STORAGE_KEY, activeEffort);
    }
  }, [activeEffort, selectedEffort]);

  const anchoredFolderName = repoPath ? getFolderBasename(repoPath) : null;
  const isDisabled = disabled || isSubmitting;
  const canSubmit = !isDisabled && value.trim().length > 0;

  React.useEffect(() => {
    const el = textareaRef.current;
    if (!el) return;
    el.style.height = "auto";
    el.style.height = `${Math.min(el.scrollHeight, 180)}px`;
  }, [value]);

  function handleModelChange(nextModelId: string) {
    setSelectedModel(nextModelId);
    writeStoredValue(MODEL_STORAGE_KEY, nextModelId);
  }

  function handleEffortChange(nextEffort: string) {
    setSelectedEffort(nextEffort);
    writeStoredValue(EFFORT_STORAGE_KEY, nextEffort);
  }

  async function submitPrompt() {
    const trimmed = value.trim();
    if (!trimmed || isDisabled) return;

    const previous = value;
    setValue("");
    try {
      await onSubmit({
        prompt: trimmed,
        ...(activeModel ? { model: activeModel.id } : {}),
        ...(activeEffort ? { effort: activeEffort } : {}),
      });
    } catch {
      // Restore draft if submission fails so the user doesn't lose their prompt.
      setValue(previous);
    }
  }

  function handleKeyDown(event: React.KeyboardEvent<HTMLTextAreaElement>) {
    if (event.key === "Enter" && !event.shiftKey) {
      event.preventDefault();
      void submitPrompt();
    }
  }

  return (
    <div className="bg-background/95 pt-3 pb-2 backdrop-blur-xs">
      {error && (
        <div
          role="alert"
          className="mb-2.5 flex items-center justify-between gap-2 rounded-md border border-[var(--status-crimson-border)] bg-[var(--status-crimson-bg)] px-3 py-2 text-xs text-[var(--status-crimson-fg)]"
        >
          <div className="flex items-center gap-2">
            <AlertCircle className="size-3.5 shrink-0" />
            <span>{error}</span>
          </div>
          {onClearError && (
            <button
              type="button"
              onClick={onClearError}
              className="shrink-0 font-medium underline-offset-2 hover:underline cursor-pointer"
            >
              Dismiss
            </button>
          )}
        </div>
      )}

      <div
        className={cn(
          "flex flex-col rounded-lg border border-input bg-card shadow-xs transition-colors focus-within:border-ring focus-within:ring-2 focus-within:ring-ring/25",
          isDisabled && "opacity-80"
        )}
      >
        <textarea
          ref={textareaRef}
          rows={1}
          value={value}
          disabled={isDisabled}
          onChange={(e) => {
            if (error && onClearError) onClearError();
            setValue(e.target.value);
          }}
          onKeyDown={handleKeyDown}
          placeholder={
            isRunning
              ? "Send a follow-up to steer the orchestrator..."
              : "Send a message to this workstream..."
          }
          aria-label="Prompt"
          className="min-h-[44px] max-h-[180px] w-full resize-none bg-transparent px-3.5 pt-3 pb-2 text-sm text-foreground placeholder:text-muted-foreground focus:outline-none disabled:cursor-not-allowed"
        />
        <div className="flex flex-wrap items-center justify-between gap-2 px-3 pb-2.5">
          <div className="flex min-w-0 flex-wrap items-center gap-1.5">
            {models.length > 0 && activeModel && (
              <ModelEffortPicker
                models={models}
                activeModel={activeModel}
                activeEffort={activeEffort}
                disabled={isDisabled}
                onSelectModel={handleModelChange}
                onSelectEffort={handleEffortChange}
              />
            )}

            {repoPath && anchoredFolderName && (
              <span
                data-slot="workspace-folder-badge"
                title={repoPath}
                className="inline-flex h-6 max-w-[14rem] shrink-0 items-center gap-1.5 rounded-md border border-border bg-muted/60 px-2 text-[11px] font-medium text-muted-foreground"
              >
                <Folder className="size-3 shrink-0" />
                <span className="truncate">{anchoredFolderName}</span>
              </span>
            )}
          </div>

          <Button
            type="button"
            size="sm"
            disabled={!canSubmit}
            onClick={() => void submitPrompt()}
            aria-label={isSubmitting ? "Sending" : "Send prompt"}
            className="h-7 gap-1.5 px-2.5 text-xs"
          >
            {isSubmitting ? (
              <>
                <Loader2 className="size-3.5 animate-spin" />
                Send
              </>
            ) : (
              <>
                <ArrowUp className="size-3.5" />
                Send
              </>
            )}
          </Button>
        </div>
      </div>
    </div>
  );
}
