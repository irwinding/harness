import * as React from "react";
import { Link } from "@tanstack/react-router";
import { Layers, Palette } from "lucide-react";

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
  return (
    <div className="flex min-h-screen bg-background text-foreground">
      <aside className="sticky top-0 flex h-screen w-60 shrink-0 flex-col border-r border-sidebar-border bg-sidebar">
        <div className="flex items-center gap-2.5 border-b border-sidebar-border px-5 py-4">
          <div className="flex size-7 items-center justify-center rounded-md bg-primary text-primary-foreground shadow-xs">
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
                "flex items-center gap-2.5 rounded-md px-2.5 py-2 text-sm font-medium text-muted-foreground transition-colors hover:bg-sidebar-accent hover:text-sidebar-accent-foreground"
              )}
              activeProps={{
                className:
                  "bg-card text-foreground shadow-[0_1px_2px_rgba(28,25,23,0.05)] ring-1 ring-border hover:bg-card hover:text-foreground",
              }}
            >
              <Icon className="size-4 shrink-0" />
              <span>{label}</span>
            </Link>
          ))}
        </nav>

        <div className="border-t border-sidebar-border px-4 py-3">
          <div className="flex items-center justify-between text-xs text-muted-foreground">
            <span>Theme</span>
            <span className="font-mono text-[11px] text-foreground">
              warm-light
            </span>
          </div>
        </div>
      </aside>

      <main className="flex-1 overflow-y-auto">
        <div className="mx-auto w-full max-w-5xl px-8 py-8">{children}</div>
      </main>
    </div>
  );
}
