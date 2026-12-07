import * as React from "react";
import { Link } from "@tanstack/react-router";
import { Layers, Moon, Palette, Sun } from "lucide-react";

import { THEME_PRESETS, useTheme } from "@/lib/theme";
import { cn } from "@/lib/utils";

interface AppShellProps {
  children: React.ReactNode;
}

const navItems = [
  {
    to: "/workstreams" as const,
    label: "Workstreams",
    icon: Layers,
  },
  {
    to: "/design-system" as const,
    label: "Design System",
    icon: Palette,
  },
];

export function AppShell({ children }: AppShellProps) {
  const { preset, mode, setPreset, toggleMode } = useTheme();

  return (
    <div className="flex min-h-screen bg-background text-foreground">
      <aside className="sticky top-0 flex h-screen w-64 shrink-0 flex-col border-r border-sidebar-border bg-sidebar text-sidebar-foreground">
        <div className="flex items-center gap-2.5 border-b border-sidebar-border px-5 py-4">
          <div className="flex size-7 items-center justify-center rounded-md bg-sidebar-primary text-sidebar-primary-foreground shadow-xs">
            <span className="font-mono text-xs font-semibold">H</span>
          </div>
          <div className="flex flex-col">
            <span className="text-sm font-semibold leading-none tracking-tight text-sidebar-foreground">
              Harness
            </span>
            <span className="mt-1 text-[11px] leading-none text-muted-foreground">
              Agent Workspace
            </span>
          </div>
        </div>

        <nav className="flex flex-1 flex-col gap-1 p-3" aria-label="Primary">
          <p className="px-2.5 pb-1 pt-2 text-[11px] font-medium uppercase tracking-wider text-muted-foreground">
            Workspace
          </p>
          {navItems.map(({ to, label, icon: Icon }) => (
            <Link
              key={to}
              to={to}
              className={cn(
                "flex items-center gap-2.5 rounded-md px-2.5 py-2 text-sm font-medium text-muted-foreground transition-colors hover:bg-background/60 hover:text-sidebar-foreground"
              )}
              activeProps={{
                className:
                  "bg-card text-foreground shadow-xs ring-1 ring-border hover:bg-card hover:text-foreground",
              }}
            >
              <Icon className="size-4 shrink-0" />
              <span>{label}</span>
            </Link>
          ))}
        </nav>

        <div className="flex flex-col gap-2.5 border-t border-sidebar-border p-3">
          <div className="flex items-center justify-between px-1">
            <span className="text-[11px] font-medium uppercase tracking-wider text-muted-foreground">
              Theme
            </span>
            <button
              type="button"
              onClick={toggleMode}
              aria-label={`Switch to ${mode === "dark" ? "light" : "dark"} mode`}
              className="inline-flex items-center gap-1.5 rounded-md border border-border bg-card px-2 py-1 text-xs font-medium text-foreground transition-colors hover:bg-accent hover:text-accent-foreground cursor-pointer"
            >
              {mode === "dark" ? (
                <>
                  <Moon className="size-3.5 text-primary" />
                  <span>Dark</span>
                </>
              ) : (
                <>
                  <Sun className="size-3.5 text-primary" />
                  <span>Light</span>
                </>
              )}
            </button>
          </div>

          <div
            className="grid grid-cols-2 gap-1 rounded-md border border-border bg-background/70 p-1"
            role="group"
            aria-label="Theme preset"
          >
            {THEME_PRESETS.map((item) => {
              const active = preset === item.id;
              return (
                <button
                  key={item.id}
                  type="button"
                  onClick={() => setPreset(item.id)}
                  aria-pressed={active}
                  className={cn(
                    "rounded-sm px-2 py-1.5 text-xs font-medium transition-colors cursor-pointer truncate",
                    active
                      ? "bg-primary text-primary-foreground shadow-xs"
                      : "text-muted-foreground hover:bg-card/80 hover:text-foreground"
                  )}
                >
                  {item.label}
                </button>
              );
            })}
          </div>
        </div>
      </aside>

      <main className="flex-1 overflow-y-auto">
        <div className="mx-auto w-full max-w-5xl px-8 py-8">{children}</div>
      </main>
    </div>
  );
}
