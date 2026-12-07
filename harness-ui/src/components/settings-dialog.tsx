import { useState } from "react";
import { ChevronDown, Palette } from "lucide-react";

import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogTitle,
} from "@/components/ui/dialog";
import { Label } from "@/components/ui/label";
import { Separator } from "@/components/ui/separator";
import {
  THEME_PRESETS,
  type ThemeMode,
  type ThemePreset,
  useTheme,
} from "@/lib/theme";
import { cn } from "@/lib/utils";

export interface SettingsDialogProps {
  open: boolean;
  onOpenChange: (open: boolean) => void;
}

const SECTIONS = [
  {
    id: "appearance",
    label: "Appearance",
    icon: Palette,
  },
] as const;

type SectionId = (typeof SECTIONS)[number]["id"];

const SELECT_CLASSNAME =
  "flex h-9 w-44 appearance-none rounded-md border border-input bg-card pl-3 pr-9 py-1 text-sm text-foreground shadow-xs transition-colors outline-none focus-visible:border-ring focus-visible:ring-2 focus-visible:ring-ring/25 cursor-pointer";

export function SettingsDialog({ open, onOpenChange }: SettingsDialogProps) {
  const { preset, mode, setPreset, setMode } = useTheme();
  const [activeSectionId, setActiveSectionId] =
    useState<SectionId>("appearance");

  const activeSection =
    SECTIONS.find((section) => section.id === activeSectionId) ?? SECTIONS[0];

  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent className="flex h-[500px] max-h-[85vh] flex-col gap-0 overflow-hidden p-0 sm:max-w-3xl sm:flex-row">
        <DialogDescription className="sr-only">Settings</DialogDescription>

        <aside className="flex shrink-0 flex-col border-b border-border bg-sidebar p-3 text-sidebar-foreground sm:w-52 sm:border-r sm:border-b-0">
          <DialogTitle className="px-2.5 pt-2 pb-3 text-sm font-semibold tracking-tight text-sidebar-foreground">
            Settings
          </DialogTitle>

          <nav
            className="flex flex-row gap-1 overflow-x-auto sm:flex-col"
            aria-label="Settings sections"
          >
            {SECTIONS.map(({ id, label, icon: Icon }) => {
              const active = id === activeSection.id;
              return (
                <button
                  key={id}
                  type="button"
                  onClick={() => setActiveSectionId(id)}
                  aria-current={active ? "page" : undefined}
                  className={cn(
                    "flex items-center gap-2.5 rounded-md px-2.5 py-2 text-sm font-medium transition-colors outline-none focus-visible:ring-2 focus-visible:ring-sidebar-ring cursor-pointer whitespace-nowrap",
                    active
                      ? "bg-card text-foreground shadow-xs ring-1 ring-border"
                      : "text-muted-foreground hover:bg-background/60 hover:text-sidebar-foreground"
                  )}
                >
                  <Icon className="size-4 shrink-0" />
                  <span>{label}</span>
                </button>
              );
            })}
          </nav>
        </aside>

        <div className="flex flex-1 flex-col overflow-y-auto bg-card p-6 sm:p-8">
          <header className="pr-8">
            <h2 className="text-lg font-semibold tracking-tight text-foreground">
              {activeSection.label}
            </h2>
          </header>

          <Separator className="my-5" />

          {activeSection.id === "appearance" && (
            <div className="flex flex-col divide-y divide-border">
              <div className="flex items-center justify-between gap-6 py-4 first:pt-0">
                <Label htmlFor="settings-mode" className="text-sm font-medium">
                  Mode
                </Label>

                <div className="relative shrink-0">
                  <select
                    id="settings-mode"
                    value={mode}
                    onChange={(event) =>
                      setMode(event.target.value as ThemeMode)
                    }
                    className={SELECT_CLASSNAME}
                  >
                    <option value="light">Light</option>
                    <option value="dark">Dark</option>
                  </select>
                  <ChevronDown
                    aria-hidden="true"
                    className="pointer-events-none absolute top-1/2 right-2.5 size-4 -translate-y-1/2 text-muted-foreground"
                  />
                </div>
              </div>

              <div className="flex items-center justify-between gap-6 py-4">
                <Label htmlFor="settings-theme" className="text-sm font-medium">
                  Theme
                </Label>

                <div className="relative shrink-0">
                  <select
                    id="settings-theme"
                    value={preset}
                    onChange={(event) =>
                      setPreset(event.target.value as ThemePreset)
                    }
                    className={SELECT_CLASSNAME}
                  >
                    {THEME_PRESETS.map((item) => (
                      <option key={item.id} value={item.id}>
                        {item.label}
                      </option>
                    ))}
                  </select>
                  <ChevronDown
                    aria-hidden="true"
                    className="pointer-events-none absolute top-1/2 right-2.5 size-4 -translate-y-1/2 text-muted-foreground"
                  />
                </div>
              </div>
            </div>
          )}
        </div>
      </DialogContent>
    </Dialog>
  );
}
