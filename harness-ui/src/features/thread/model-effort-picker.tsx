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
  const sliderId = React.useId();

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
  const activeEffortIndex = Math.max(0, supportedEfforts.indexOf(activeEffort));
  const maxEffortIndex = Math.max(0, supportedEfforts.length - 1);
  const fillPercent =
    maxEffortIndex === 0 ? 100 : (activeEffortIndex / maxEffortIndex) * 100;
  const formattedActiveEffort = activeEffort
    ? formatEffortLabel(activeEffort)
    : "";

  const triggerLabel =
    supportedEfforts.length > 0 && formattedActiveEffort
      ? `${activeModel.display_name} ${formattedActiveEffort}`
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
          className="absolute bottom-full left-0 z-50 mb-1.5 w-60 rounded-lg border border-border bg-popover text-popover-foreground shadow-md"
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
            <div className="border-t border-border px-3 pt-2.5 pb-3">
              <div className="mb-2 flex items-center justify-between gap-2">
                <label
                  htmlFor={sliderId}
                  className="text-[11px] font-medium text-muted-foreground"
                >
                  Reasoning
                </label>
                <span
                  data-slot="reasoning-effort-value"
                  className="text-[11px] font-semibold text-foreground"
                >
                  {formattedActiveEffort}
                </span>
              </div>

              <div className="relative flex h-5 items-center">
                <input
                  id={sliderId}
                  type="range"
                  min={0}
                  max={maxEffortIndex}
                  step={1}
                  value={activeEffortIndex}
                  disabled={disabled || supportedEfforts.length <= 1}
                  aria-label="Reasoning effort"
                  aria-valuetext={formattedActiveEffort}
                  data-slot="reasoning-effort-slider"
                  onChange={(event) => {
                    const nextEffort =
                      supportedEfforts[Number(event.target.value)];
                    if (nextEffort) {
                      onSelectEffort(nextEffort);
                    }
                  }}
                  className="peer absolute inset-0 z-10 h-full w-full cursor-pointer opacity-0 disabled:cursor-default"
                />

                <div className="pointer-events-none relative mx-1.5 h-1 w-full rounded-full bg-muted peer-focus-visible:[&>[data-slot=slider-thumb]]:ring-2 peer-focus-visible:[&>[data-slot=slider-thumb]]:ring-ring/40">
                  <div
                    className="absolute inset-y-0 left-0 rounded-full bg-primary transition-[width] duration-75"
                    style={{ width: `${fillPercent}%` }}
                  />

                  {supportedEfforts.map((effort, index) => {
                    const stopPercent =
                      maxEffortIndex === 0
                        ? 100
                        : (index / maxEffortIndex) * 100;
                    const isReached = index <= activeEffortIndex;
                    return (
                      <span
                        key={effort}
                        aria-hidden="true"
                        style={{ left: `${stopPercent}%` }}
                        className={cn(
                          "absolute top-1/2 size-1.5 -translate-x-1/2 -translate-y-1/2 rounded-full transition-colors",
                          isReached ? "bg-primary" : "bg-muted-foreground/35"
                        )}
                      />
                    );
                  })}

                  <span
                    data-slot="slider-thumb"
                    aria-hidden="true"
                    style={{ left: `${fillPercent}%` }}
                    className="absolute top-1/2 size-3.5 -translate-x-1/2 -translate-y-1/2 rounded-full border-2 border-primary bg-popover shadow-xs transition-[left,box-shadow] duration-75"
                  />
                </div>
              </div>
            </div>
          )}
        </div>
      )}
    </div>
  );
}
