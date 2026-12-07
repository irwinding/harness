import * as React from "react";
import { AlertCircle, ArrowUp, Loader2 } from "lucide-react";

import { Button } from "@/components/ui/button";
import { cn } from "@/lib/utils";

export interface PromptComposerProps {
  disabled?: boolean;
  isRunning?: boolean;
  error?: string | null;
  onClearError?: () => void;
  onSubmit: (prompt: string) => Promise<void>;
}

export function PromptComposer({
  disabled = false,
  isRunning = false,
  error = null,
  onClearError,
  onSubmit,
}: PromptComposerProps) {
  const [value, setValue] = React.useState("");
  const textareaRef = React.useRef<HTMLTextAreaElement | null>(null);

  const isDisabled = disabled || isRunning;
  const canSubmit = !isDisabled && value.trim().length > 0;

  React.useEffect(() => {
    const el = textareaRef.current;
    if (!el) return;
    el.style.height = "auto";
    el.style.height = `${Math.min(el.scrollHeight, 180)}px`;
  }, [value]);

  async function submitPrompt() {
    const trimmed = value.trim();
    if (!trimmed || isDisabled) return;

    const previous = value;
    setValue("");
    try {
      await onSubmit(trimmed);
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
    <div className="sticky bottom-0 z-10 bg-background/95 pt-3 pb-2 backdrop-blur-xs">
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
              ? "Orchestrator is working..."
              : "Send a message to this workstream..."
          }
          aria-label="Prompt"
          className="min-h-[44px] max-h-[180px] w-full resize-none bg-transparent px-3.5 pt-3 pb-2 text-sm text-foreground placeholder:text-muted-foreground focus:outline-none disabled:cursor-not-allowed"
        />
        <div className="flex items-center justify-between gap-2 px-3 pb-2.5">
          <span className="text-[11px] text-muted-foreground">
            {isRunning
              ? "Waiting for current turn to finish"
              : "Enter to send · Shift+Enter for newline"}
          </span>
          <Button
            type="button"
            size="sm"
            disabled={!canSubmit}
            onClick={() => void submitPrompt()}
            aria-label={isRunning ? "Running" : "Send prompt"}
            className="h-7 gap-1.5 px-2.5 text-xs"
          >
            {isRunning ? (
              <>
                <Loader2 className="size-3.5 animate-spin" />
                Running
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
