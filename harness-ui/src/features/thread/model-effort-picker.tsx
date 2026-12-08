import * as React from "react";
import { Check, ChevronDown } from "lucide-react";

import type { ModelOption } from "@/features/agents/api";
import { cn } from "@/lib/utils";

export function formatEffortLabel(effort: string): string {
  switch (effort.toLowerCase()) {
    case "xhigh":
      return "Extra High";
    default:
      return effort.charAt(0).toUpperCase() + effort.slice(1);
  }
}

export interface ModelEffortPickerProps {
  models: ModelOption[];
  activeModel: ModelOption;
  activeEffort: string;
  disabled?: boolean;
  onSelectModel: (modelId: string) => void;
  onSelectEffort: (effort: string) => void;
}

export function ModelEffortPicker({
  models,
  activeModel,
  activeEffort,
  disabled = false,
  onSelectModel,
  onSelectEffort,
}: ModelEffortPickerProps) {
  const [open, setOpen] = React.useState(false);
  const containerRef = React.useRef<HTMLDivElement | null>(null);
  const triggerRef = React.useRef<HTMLButtonElement | null>(null);

  React.useEffect(() => {
    if (disabled) {
      setOpen(false);
    }
  }, [disabled]);

  React.useEffect(() => {
    if (!open) return;

    function handleMouseDown(event: MouseEvent) {
      if (
        containerRef.current &&
        event.target instanceof Node &&
        !containerRef.current.contains(event.target)
      ) {
        setOpen(false);
      }
    }

    function handleKeyDown(event: KeyboardEvent) {
      if (event.key === "Escape") {
        event.preventDefault();
        setOpen(false);
        triggerRef.current?.focus();
      }
    }

    document.addEventListener("mousedown", handleMouseDown);
    document.addEventListener("keydown", handleKeyDown);
    return () => {
      document.removeEventListener("mousedown", handleMouseDown);
      document.removeEventListener("keydown", handleKeyDown);
    };
  }, [open]);

  const supportedEfforts = activeModel.supported_reasoning_efforts;
  const triggerLabel =
    supportedEfforts.length > 0 && activeEffort
      ? `${activeModel.display_name} ${formatEffortLabel(activeEffort)}`
      : activeModel.display_name;

  return (
    <div ref={containerRef} className="relative inline-flex items-center">
      <button
        ref={triggerRef}
        type="button"
        disabled={disabled}
        aria-haspopup="true"
        aria-expanded={open}
        aria-label="Model and reasoning effort"
        data-slot="model-effort-trigger"
        onClick={() => setOpen((prev) => !prev)}
        className="inline-flex h-6 items-center gap-1 rounded-md px-2 text-[11px] font-medium text-muted-foreground transition-colors hover:bg-muted/70 hover:text-foreground focus-visible:outline-none focus-visible:ring-1 focus-visible:ring-ring disabled:cursor-not-allowed disabled:opacity-60 cursor-pointer"
      >
        <span className="truncate">{triggerLabel}</span>
        <ChevronDown
          aria-hidden="true"
          className={cn(
            "size-3 shrink-0 text-muted-foreground transition-transform",
            open && "rotate-180"
          )}
        />
      </button>

      {open && !disabled && (
        <div
          role="dialog"
          aria-label="Model and reasoning effort"
          data-slot="model-effort-popover"
          className="absolute bottom-full left-0 z-50 mb-1.5 min-w-56 rounded-lg border border-border bg-popover text-popover-foreground shadow-md"
        >
          <div className="p-1" role="listbox" aria-label="Models">
            {models.map((model) => {
              const isSelected = model.id === activeModel.id;
              return (
                <button
                  key={model.id}
                  type="button"
                  role="option"
                  aria-selected={isSelected}
                  onClick={() => onSelectModel(model.id)}
                  className={cn(
                    "flex w-full items-center justify-between gap-3 rounded-md px-2.5 py-1.5 text-left text-xs font-medium outline-none transition-colors hover:bg-accent hover:text-accent-foreground focus-visible:bg-accent focus-visible:text-accent-foreground cursor-pointer",
                    isSelected && "text-foreground"
                  )}
                >
                  <span className="truncate">{model.display_name}</span>
                  {isSelected && (
                    <Check
                      aria-hidden="true"
                      className="size-3.5 shrink-0 text-primary"
                    />
                  )}
                </button>
              );
            })}
          </div>

          {supportedEfforts.length > 0 && (
            <div className="border-t border-border p-1.5">
              <div
                role="radiogroup"
                aria-label="Reasoning effort"
                className="flex items-center gap-1 rounded-md bg-muted/60 p-0.5"
              >
                {supportedEfforts.map((effort) => {
                  const isSelected = effort === activeEffort;
                  return (
                    <button
                      key={effort}
                      type="button"
                      role="radio"
                      aria-checked={isSelected}
                      onClick={() => {
                        onSelectEffort(effort);
                        setOpen(false);
                      }}
                      className={cn(
                        "flex-1 whitespace-nowrap rounded-sm px-2 py-1 text-center text-[11px] font-medium outline-none transition-colors focus-visible:ring-1 focus-visible:ring-ring cursor-pointer",
                        isSelected
                          ? "bg-primary text-primary-foreground shadow-xs"
                          : "text-muted-foreground hover:bg-accent/60 hover:text-foreground"
                      )}
                    >
                      {formatEffortLabel(effort)}
                    </button>
                  );
                })}
              </div>
            </div>
          )}
        </div>
      )}
    </div>
  );
}
