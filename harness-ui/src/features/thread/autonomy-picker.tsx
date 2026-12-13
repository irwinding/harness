import * as React from "react";
import {
  Check,
  ChevronDown,
  Eye,
  Shield,
  ShieldAlert,
  ShieldCheck,
} from "lucide-react";

import type { AutonomyLevel } from "@/features/agents/api";
import { cn } from "@/lib/utils";

interface AutonomyOption {
  value: AutonomyLevel;
  label: string;
  Icon: typeof Shield;
  isDanger?: boolean;
}

export const AUTONOMY_OPTIONS: readonly AutonomyOption[] = [
  { value: "read_only", label: "Read-only", Icon: Eye },
  { value: "default", label: "Default", Icon: Shield },
  { value: "workspace_auto", label: "Workspace Auto", Icon: ShieldCheck },
  { value: "full_auto", label: "Full Auto", Icon: ShieldAlert, isDanger: true },
] as const;

export function isAutonomyLevel(value: string | null): value is AutonomyLevel {
  return (
    value === "read_only" ||
    value === "default" ||
    value === "workspace_auto" ||
    value === "full_auto"
  );
}

export interface AutonomyPickerProps {
  value: AutonomyLevel;
  disabled?: boolean;
  onChange: (level: AutonomyLevel) => void;
}

export function AutonomyPicker({
  value,
  disabled = false,
  onChange,
}: AutonomyPickerProps) {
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

  const activeOption =
    AUTONOMY_OPTIONS.find((opt) => opt.value === value) ?? AUTONOMY_OPTIONS[1];
  const ActiveIcon = activeOption.Icon;
  const isFullAuto = activeOption.value === "full_auto";

  return (
    <div ref={containerRef} className="relative inline-flex items-center">
      <button
        ref={triggerRef}
        type="button"
        disabled={disabled}
        aria-haspopup="listbox"
        aria-expanded={open}
        aria-label="Autonomy level"
        data-slot="autonomy-trigger"
        data-autonomy={activeOption.value}
        onClick={() => setOpen((prev) => !prev)}
        className={cn(
          "inline-flex h-6 items-center gap-1 rounded-md px-2 text-[11px] font-medium transition-colors focus-visible:outline-none focus-visible:ring-1 focus-visible:ring-ring disabled:cursor-not-allowed disabled:opacity-60 cursor-pointer",
          isFullAuto
            ? "border border-[var(--status-amber-border)] bg-[var(--status-amber-bg)] text-[var(--status-amber-fg)] hover:bg-[var(--status-amber-bg)]/80"
            : "text-muted-foreground hover:bg-muted/70 hover:text-foreground"
        )}
      >
        <ActiveIcon
          aria-hidden="true"
          className={cn(
            "size-3 shrink-0",
            isFullAuto ? "text-[var(--status-amber-fg)]" : "text-muted-foreground"
          )}
        />
        <span className="truncate">{activeOption.label}</span>
        <ChevronDown
          aria-hidden="true"
          className={cn(
            "size-3 shrink-0 transition-transform",
            isFullAuto ? "text-[var(--status-amber-fg)]" : "text-muted-foreground",
            open && "rotate-180"
          )}
        />
      </button>

      {open && !disabled && (
        <div
          role="listbox"
          aria-label="Autonomy level"
          data-slot="autonomy-popover"
          className="absolute bottom-full left-0 z-50 mb-1.5 w-48 rounded-lg border border-border bg-popover p-1 text-popover-foreground shadow-md"
        >
          {AUTONOMY_OPTIONS.map((option) => {
            const isSelected = option.value === activeOption.value;
            const OptionIcon = option.Icon;
            return (
              <button
                key={option.value}
                type="button"
                role="option"
                aria-selected={isSelected}
                data-autonomy-option={option.value}
                onClick={() => {
                  onChange(option.value);
                  setOpen(false);
                }}
                className={cn(
                  "flex w-full items-center justify-between gap-2.5 rounded-md px-2.5 py-1.5 text-left text-xs font-medium outline-none transition-colors hover:bg-accent hover:text-accent-foreground focus-visible:bg-accent focus-visible:text-accent-foreground cursor-pointer",
                  option.isDanger
                    ? "text-[var(--status-amber-fg)]"
                    : isSelected
                      ? "text-foreground"
                      : "text-popover-foreground"
                )}
              >
                <span className="flex min-w-0 items-center gap-2">
                  <OptionIcon
                    aria-hidden="true"
                    className={cn(
                      "size-3.5 shrink-0",
                      option.isDanger
                        ? "text-[var(--status-amber-fg)]"
                        : "text-muted-foreground"
                    )}
                  />
                  <span className="truncate">{option.label}</span>
                </span>
                {isSelected && (
                  <Check
                    aria-hidden="true"
                    className={cn(
                      "size-3.5 shrink-0",
                      option.isDanger
                        ? "text-[var(--status-amber-fg)]"
                        : "text-primary"
                    )}
                  />
                )}
              </button>
            );
          })}
        </div>
      )}
    </div>
  );
}
