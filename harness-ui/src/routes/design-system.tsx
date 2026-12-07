import * as React from "react";
import { createFileRoute } from "@tanstack/react-router";
import { Moon, Plus, RefreshCw, Sun, Terminal, Trash2 } from "lucide-react";

import {
  StatusBadge,
  type AgentRole,
  type AgentStatus,
  type WorkstreamStatus,
} from "@/components/status-badge";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import {
  Card,
  CardContent,
  CardDescription,
  CardFooter,
  CardHeader,
  CardTitle,
} from "@/components/ui/card";
import {
  Dialog,
  DialogClose,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
  DialogTrigger,
} from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { Separator } from "@/components/ui/separator";
import {
  THEME_PRESETS,
  useTheme,
  type ThemeMode,
  type ThemePreset,
} from "@/lib/theme";

export const Route = createFileRoute("/design-system")({
  component: DesignSystemPage,
});

interface TokenSpec {
  name: string;
  token: string;
  swatch: string;
  values: Record<ThemePreset, Record<ThemeMode, string>>;
}

const COLOR_TOKENS: TokenSpec[] = [
  {
    name: "Background",
    token: "--background",
    swatch: "bg-background",
    values: {
      "solar-dusk": { light: "#FDFBF7", dark: "#1C1917" },
      "cosmic-night": { light: "#F5F5FF", dark: "#0F0F1A" },
    },
  },
  {
    name: "Card",
    token: "--card",
    swatch: "bg-card",
    values: {
      "solar-dusk": { light: "#F8F4EE", dark: "#292524" },
      "cosmic-night": { light: "#FFFFFF", dark: "#1A1A2E" },
    },
  },
  {
    name: "Sidebar",
    token: "--sidebar",
    swatch: "bg-sidebar",
    values: {
      "solar-dusk": { light: "#F1E9DA", dark: "#292524" },
      "cosmic-night": { light: "#F0F0FA", dark: "#1A1A2E" },
    },
  },
  {
    name: "Border",
    token: "--border",
    swatch: "bg-border",
    values: {
      "solar-dusk": { light: "#E4D9BC", dark: "#44403C" },
      "cosmic-night": { light: "#E0E0F0", dark: "#303052" },
    },
  },
  {
    name: "Foreground",
    token: "--foreground",
    swatch: "bg-foreground",
    values: {
      "solar-dusk": { light: "#4A3B33", dark: "#F5F5F4" },
      "cosmic-night": { light: "#2A2A4A", dark: "#E2E2F5" },
    },
  },
  {
    name: "Muted Ink",
    token: "--muted-foreground",
    swatch: "bg-muted-foreground",
    values: {
      "solar-dusk": { light: "#78716C", dark: "#A8A29E" },
      "cosmic-night": { light: "#6C6C8A", dark: "#A0A0C0" },
    },
  },
  {
    name: "Primary",
    token: "--primary",
    swatch: "bg-primary",
    values: {
      "solar-dusk": { light: "#B45309", dark: "#F97316" },
      "cosmic-night": { light: "#6E56CF", dark: "#A48FFF" },
    },
  },
  {
    name: "Destructive",
    token: "--destructive",
    swatch: "bg-destructive",
    values: {
      "solar-dusk": { light: "#991B1B", dark: "#DC2626" },
      "cosmic-night": { light: "#FF5470", dark: "#FF5470" },
    },
  },
];

const WORKSTREAM_STATUSES: WorkstreamStatus[] = ["active", "archived"];
const AGENT_STATUSES: AgentStatus[] = ["idle", "running", "done", "error"];
const AGENT_ROLES: AgentRole[] = ["orchestrator", "worker"];

function DesignSystemPage() {
  const { preset, mode, setPreset, setMode } = useTheme();
  const [dialogOpen, setDialogOpen] = React.useState(false);
  const [sampleName, setSampleName] = React.useState("payments-refactor");

  const activeMeta =
    THEME_PRESETS.find((item) => item.id === preset) ?? THEME_PRESETS[0];

  return (
    <div className="flex flex-col gap-10 pb-12">
      <header className="flex flex-col gap-4 sm:flex-row sm:items-end sm:justify-between">
        <div className="flex flex-col gap-1.5">
          <div className="flex flex-wrap items-center gap-2">
            <Badge variant="muted" className="font-mono text-[11px]">
              {preset} · {mode}
            </Badge>
            <span className="text-xs text-muted-foreground">
              Tailwind CSS v4 + shadcn/ui + tweakcn presets
            </span>
          </div>
          <h1 className="text-2xl font-semibold tracking-tight text-foreground">
            Harness Design System
          </h1>
          <p className="max-w-2xl text-sm text-muted-foreground">
            {activeMeta.description}
          </p>
        </div>

        <div className="flex flex-wrap items-center gap-2">
          <div
            className="inline-flex rounded-md border border-border bg-card p-1"
            role="group"
            aria-label="Select theme preset"
          >
            {THEME_PRESETS.map((item) => (
              <Button
                key={item.id}
                size="sm"
                variant={preset === item.id ? "default" : "ghost"}
                onClick={() => setPreset(item.id)}
              >
                {item.label}
              </Button>
            ))}
          </div>

          <div
            className="inline-flex rounded-md border border-border bg-card p-1"
            role="group"
            aria-label="Select color mode"
          >
            <Button
              size="sm"
              variant={mode === "light" ? "secondary" : "ghost"}
              onClick={() => setMode("light")}
            >
              <Sun className="size-3.5" />
              Light
            </Button>
            <Button
              size="sm"
              variant={mode === "dark" ? "secondary" : "ghost"}
              onClick={() => setMode("dark")}
            >
              <Moon className="size-3.5" />
              Dark
            </Button>
          </div>
        </div>
      </header>

      <div className="grid grid-cols-2 gap-3 rounded-lg border border-border bg-card p-4 text-xs sm:grid-cols-5">
        <div className="flex flex-col gap-0.5">
          <span className="text-muted-foreground">Preset</span>
          <code className="font-medium text-foreground">{preset}</code>
        </div>
        <div className="flex flex-col gap-0.5">
          <span className="text-muted-foreground">Mode</span>
          <code className="font-medium text-foreground">{mode}</code>
        </div>
        <div className="flex flex-col gap-0.5">
          <span className="text-muted-foreground">UI Font</span>
          <code className="font-medium text-foreground">
            {activeMeta.fontSans}
          </code>
        </div>
        <div className="flex flex-col gap-0.5">
          <span className="text-muted-foreground">Mono Font</span>
          <code className="font-medium text-foreground">
            {activeMeta.fontMono}
          </code>
        </div>
        <div className="flex flex-col gap-0.5">
          <span className="text-muted-foreground">Base Radius</span>
          <code className="font-medium text-foreground">
            {activeMeta.radius}
          </code>
        </div>
      </div>

      <Separator />

      {/* 1. Color Tokens */}
      <section className="flex flex-col gap-4">
        <div>
          <h2 className="text-base font-semibold tracking-tight">
            Color Tokens ({activeMeta.label} ·{" "}
            {mode === "dark" ? "Dark" : "Light"})
          </h2>
          <p className="text-sm text-muted-foreground">
            Live swatches and hex values for the active tweakcn preset and mode.
          </p>
        </div>

        <div className="grid grid-cols-2 gap-3 sm:grid-cols-4">
          {COLOR_TOKENS.map((item) => (
            <div
              key={item.token}
              className="flex flex-col overflow-hidden rounded-lg border border-border bg-card"
            >
              <div
                className={`h-14 w-full border-b border-border ${item.swatch}`}
              />
              <div className="flex flex-col gap-0.5 p-3">
                <span className="text-xs font-medium text-foreground">
                  {item.name}
                </span>
                <code className="text-[11px] text-muted-foreground">
                  {item.token}
                </code>
                <code className="text-[11px] text-muted-foreground">
                  {item.values[preset][mode]}
                </code>
              </div>
            </div>
          ))}
        </div>
      </section>

      {/* 2. Typography & Monospace Tokens */}
      <section className="flex flex-col gap-4">
        <div>
          <h2 className="text-base font-semibold tracking-tight">
            Typography & Monospace Tokens
          </h2>
          <p className="text-sm text-muted-foreground">
            {activeMeta.fontSans} for UI hierarchy; {activeMeta.fontMono} for
            identifiers, workspace paths, and RBAC permissions.
          </p>
        </div>

        <Card>
          <CardContent className="flex flex-col gap-5 pt-5">
            <div className="flex flex-col gap-1">
              <span className="text-xs text-muted-foreground">
                Display / Page Title
              </span>
              <p className="text-2xl font-semibold tracking-tight">
                Workstream Orchestration
              </p>
            </div>

            <Separator />

            <div className="flex flex-col gap-1">
              <span className="text-xs text-muted-foreground">
                Section Heading & Body Copy
              </span>
              <p className="text-base font-semibold">
                Workspace Isolation & Agent Lifecycle
              </p>
              <p className="text-sm leading-relaxed text-muted-foreground">
                Each workstream owns a dedicated filesystem directory and
                coordinates one orchestrator with zero or more worker agents.
              </p>
            </div>

            <Separator />

            <div className="grid gap-3 sm:grid-cols-3">
              <div className="flex flex-col gap-1 rounded-md border border-border bg-background p-3">
                <span className="text-[11px] uppercase tracking-wider text-muted-foreground">
                  Resource ID
                </span>
                <code className="text-xs font-medium text-foreground">
                  ws_01jq8k2m4n6p8r0t2v
                </code>
              </div>
              <div className="flex flex-col gap-1 rounded-md border border-border bg-background p-3">
                <span className="text-[11px] uppercase tracking-wider text-muted-foreground">
                  Workspace Path
                </span>
                <code className="text-xs font-medium text-foreground">
                  workspaces/ws_01jq8k2m/
                </code>
              </div>
              <div className="flex flex-col gap-1 rounded-md border border-border bg-background p-3">
                <span className="text-[11px] uppercase tracking-wider text-muted-foreground">
                  RBAC Permissions
                </span>
                <code className="text-xs font-medium text-foreground">
                  worker:spawn · workspace:write · workspace:read
                </code>
              </div>
            </div>
          </CardContent>
        </Card>
      </section>

      {/* 3. StatusBadge & Role Chips */}
      <section className="flex flex-col gap-4">
        <div>
          <h2 className="text-base font-semibold tracking-tight">
            Domain Status & Role Badges
          </h2>
          <p className="text-sm text-muted-foreground">
            Mapped 1:1 to Rust domain enums with accessible light and dark mode
            contrast.
          </p>
        </div>

        <Card>
          <CardContent className="grid gap-6 pt-5 sm:grid-cols-3">
            <div className="flex flex-col gap-2.5">
              <span className="text-xs font-medium text-muted-foreground">
                WorkstreamStatus
              </span>
              <div className="flex flex-wrap gap-2">
                {WORKSTREAM_STATUSES.map((status) => (
                  <StatusBadge key={status} status={status} />
                ))}
              </div>
            </div>

            <div className="flex flex-col gap-2.5">
              <span className="text-xs font-medium text-muted-foreground">
                AgentStatus
              </span>
              <div className="flex flex-wrap gap-2">
                {AGENT_STATUSES.map((status) => (
                  <StatusBadge key={status} status={status} />
                ))}
              </div>
            </div>

            <div className="flex flex-col gap-2.5">
              <span className="text-xs font-medium text-muted-foreground">
                AgentRole
              </span>
              <div className="flex flex-wrap gap-2">
                {AGENT_ROLES.map((role) => (
                  <StatusBadge key={role} status={role} />
                ))}
              </div>
            </div>
          </CardContent>
        </Card>
      </section>

      {/* 4. Buttons & Badges */}
      <section className="grid gap-6 md:grid-cols-2">
        <div className="flex flex-col gap-4">
          <div>
            <h2 className="text-base font-semibold tracking-tight">Buttons</h2>
            <p className="text-sm text-muted-foreground">
              Action hierarchy across primary, secondary, outline, ghost, and
              destructive intents.
            </p>
          </div>
          <Card className="flex-1">
            <CardContent className="flex flex-col gap-4 pt-5">
              <div className="flex flex-wrap items-center gap-2">
                <Button>
                  <Plus className="size-4" />
                  New Workstream
                </Button>
                <Button variant="secondary">Secondary</Button>
                <Button variant="outline">Outline</Button>
                <Button variant="ghost">Ghost</Button>
                <Button variant="destructive">
                  <Trash2 className="size-4" />
                  Delete
                </Button>
                <Button variant="link">Link</Button>
              </div>
              <Separator />
              <div className="flex flex-wrap items-center gap-2">
                <Button size="sm">Small</Button>
                <Button size="default">Default</Button>
                <Button size="lg">Large</Button>
                <Button size="icon" variant="outline" aria-label="Refresh">
                  <RefreshCw className="size-4" />
                </Button>
                <Button disabled>Disabled</Button>
              </div>
            </CardContent>
          </Card>
        </div>

        <div className="flex flex-col gap-4">
          <div>
            <h2 className="text-base font-semibold tracking-tight">
              Generic Badges
            </h2>
            <p className="text-sm text-muted-foreground">
              Compact metadata labels for tags, counts, and lightweight flags.
            </p>
          </div>
          <Card className="flex-1">
            <CardContent className="flex flex-col gap-4 pt-5">
              <div className="flex flex-wrap items-center gap-2">
                <Badge>Primary</Badge>
                <Badge variant="secondary">Secondary</Badge>
                <Badge variant="outline">Outline</Badge>
                <Badge variant="muted">Muted</Badge>
                <Badge variant="destructive">Destructive</Badge>
              </div>
              <Separator />
              <div className="flex flex-wrap items-center gap-2">
                <Badge variant="outline" className="font-mono">
                  <Terminal className="size-3" />
                  codex-cli
                </Badge>
                <Badge variant="muted" className="font-mono">
                  v0.1.0
                </Badge>
                <Badge variant="secondary">3 agents</Badge>
              </div>
            </CardContent>
          </Card>
        </div>
      </section>

      {/* 5. Cards, Inputs, Separator & Interactive Dialog */}
      <section className="grid gap-6 md:grid-cols-2">
        <div className="flex flex-col gap-4">
          <div>
            <h2 className="text-base font-semibold tracking-tight">
              Inputs, Labels & Separator
            </h2>
            <p className="text-sm text-muted-foreground">
              Form controls styled with active theme borders, surfaces, and
              focus rings.
            </p>
          </div>

          <Card className="flex-1">
            <CardContent className="flex flex-col gap-4 pt-5">
              <div className="flex flex-col gap-1.5">
                <Label htmlFor="ds-workstream-name">Workstream name</Label>
                <Input
                  id="ds-workstream-name"
                  placeholder="e.g. billing-migration"
                  defaultValue="payments-refactor"
                />
              </div>

              <div className="flex flex-col gap-1.5">
                <Label htmlFor="ds-workspace-path">Workspace path</Label>
                <Input
                  id="ds-workspace-path"
                  className="font-mono text-xs"
                  defaultValue="workspaces/ws_01jq8k2m4n6p8r0t2v"
                  disabled
                />
              </div>

              <Separator />

              <div className="flex h-6 items-center gap-3 text-xs text-muted-foreground">
                <span>Horizontal & vertical separators</span>
                <Separator orientation="vertical" />
                <code className="text-foreground">
                  1px {COLOR_TOKENS[3].values[preset][mode]}
                </code>
              </div>
            </CardContent>
          </Card>
        </div>

        <div className="flex flex-col gap-4">
          <div>
            <h2 className="text-base font-semibold tracking-tight">
              Card & Interactive Dialog
            </h2>
            <p className="text-sm text-muted-foreground">
              Example domain card paired with a Radix-backed modal dialog.
            </p>
          </div>

          <Card className="flex-1">
            <CardHeader>
              <div className="flex items-start justify-between gap-2">
                <div>
                  <CardTitle>{sampleName}</CardTitle>
                  <CardDescription className="mt-1 font-mono text-xs">
                    ws_01jq8k2m4n6p8r0t2v
                  </CardDescription>
                </div>
                <StatusBadge status="active" />
              </div>
            </CardHeader>
            <CardContent className="flex flex-wrap items-center gap-2">
              <StatusBadge status="orchestrator" />
              <StatusBadge status="running" />
              <StatusBadge status="worker" />
              <StatusBadge status="done" />
            </CardContent>
            <CardFooter className="mt-auto justify-between border-t border-border pt-4">
              <span className="text-xs text-muted-foreground">
                Test the accessible modal primitive
              </span>

              <Dialog open={dialogOpen} onOpenChange={setDialogOpen}>
                <DialogTrigger asChild>
                  <Button size="sm">Open Dialog</Button>
                </DialogTrigger>
                <DialogContent>
                  <DialogHeader>
                    <DialogTitle>Rename Workstream</DialogTitle>
                    <DialogDescription>
                      This interactive dialog verifies focus trapping, backdrop
                      styling, and form controls in {activeMeta.label} ({mode}).
                    </DialogDescription>
                  </DialogHeader>

                  <div className="flex flex-col gap-2 py-2">
                    <Label htmlFor="dialog-ws-name">Display name</Label>
                    <Input
                      id="dialog-ws-name"
                      value={sampleName}
                      onChange={(e) => setSampleName(e.target.value)}
                    />
                  </div>

                  <DialogFooter>
                    <DialogClose asChild>
                      <Button variant="outline">Cancel</Button>
                    </DialogClose>
                    <Button onClick={() => setDialogOpen(false)}>
                      Save changes
                    </Button>
                  </DialogFooter>
                </DialogContent>
              </Dialog>
            </CardFooter>
          </Card>
        </div>
      </section>
    </div>
  );
}
