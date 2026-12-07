import { ChevronDown } from "lucide-react";

import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogHeader,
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

export interface SettingsDialogProps {
  open: boolean;
  onOpenChange: (open: boolean) => void;
}

const SELECT_CLASSNAME =
  "flex h-9 w-full appearance-none rounded-md border border-input bg-card pl-3 pr-9 py-1 text-sm text-foreground shadow-xs transition-colors outline-none focus-visible:border-ring focus-visible:ring-2 focus-visible:ring-ring/25 cursor-pointer";

export function SettingsDialog({ open, onOpenChange }: SettingsDialogProps) {
  const { preset, mode, setPreset, setMode } = useTheme();
  const activePreset = THEME_PRESETS.find((item) => item.id === preset);

  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent className="sm:max-w-md">
        <DialogHeader>
          <DialogTitle>Settings</DialogTitle>
          <DialogDescription>
            Customize your workspace appearance.
          </DialogDescription>
        </DialogHeader>

        <Separator />

        <section className="flex flex-col gap-4" aria-labelledby="appearance-heading">
          <div>
            <h3
              id="appearance-heading"
              className="text-sm font-medium text-foreground"
            >
              Appearance
            </h3>
            <p className="mt-0.5 text-xs text-muted-foreground">
              Changes apply immediately and are saved locally.
            </p>
          </div>

          <div className="grid gap-4">
            <div className="flex flex-col gap-2">
              <Label htmlFor="settings-mode">Mode</Label>
              <div className="relative">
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

            <div className="flex flex-col gap-2">
              <Label htmlFor="settings-theme">Theme</Label>
              <div className="relative">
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
              {activePreset && (
                <p className="text-xs text-muted-foreground">
                  {activePreset.description}
                </p>
              )}
            </div>
          </div>
        </section>
      </DialogContent>
    </Dialog>
  );
}
