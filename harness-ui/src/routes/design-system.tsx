import * as React from "react";
import { createFileRoute } from "@tanstack/react-router";
import { Plus, RefreshCw, Terminal, Trash2 } from "lucide-react";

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

export const Route = createFileRoute("/design-system")({
  component: DesignSystemPage,
});

const COLOR_TOKENS = [
  { name: "Background", token: "--background", hex: "#FAF9F6", swatch: "bg-background" },
  { name: "Card", token: "--card", hex: "#FFFFFF", swatch: "bg-card" },
  { name: "Sidebar / Muted", token: "--sidebar", hex: "#F3F1EC", swatch: "bg-sidebar" },
  { name: "Border", token: "--border", hex: "#E5E1D8", swatch: "bg-border" },
  { name: "Foreground", token: "--foreground", hex: "#1C1917", swatch: "bg-foreground" },
  { name: "Muted Ink", token: "--muted-foreground", hex: "#57534E", swatch: "bg-muted-foreground" },
  { name: "Primary Accent", token: "--primary", hex: "#B45309", swatch: "bg-primary" },
  { name: "Destructive", token: "--destructive", hex: "#B91C1C", swatch: "bg-destructive" },
];

const WORKSTREAM_STATUSES: WorkstreamStatus[] = ["active", "archived"];
const AGENT_STATUSES: AgentStatus[] = ["idle", "running", "done", "error"];
const AGENT_ROLES: AgentRole[] = ["orchestrator", "worker"];

function DesignSystemPage() {
  const [dialogOpen, setDialogOpen] = React.useState(false);
  const [sampleName, setSampleName] = React.useState("payments-refactor");

  return (
    <div className="flex flex-col gap-10 pb-12">
      <header className="flex flex-col gap-1.5">
        <div className="flex items-center gap-2">
          <Badge variant="muted" className="font-mono text-[11px]">
            warm-light
          </Badge>
          <span className="text-xs text-muted-foreground">
            Tailwind CSS v4 + shadcn/ui
          </span>
        </div>
        <h1 className="text-2xl font-semibold tracking-tight text-foreground">
          Harness Design System
        </h1>
        <p className="max-w-2xl text-sm text-muted-foreground">
          Core surfaces, typography, domain status semantics, and reusable UI
          primitives for managing workstreams and agents.
        </p>
      </header>

      <Separator />

      {/* 1. Color Tokens */}
      <section className="flex flex-col gap-4">
        <div>
          <h2 className="text-base font-semibold tracking-tight">
            Color Tokens
          </h2>
          <p className="text-sm text-muted-foreground">
            Warm off-white canvas, crisp white cards, soft stone chrome, and
            terracotta primary accent.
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
                  {item.hex}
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
            Inter for UI hierarchy; JetBrains Mono for identifiers, workspace
            paths, and RBAC permissions.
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
                  RBAC Permission
                </span>
                <code className="text-xs font-medium text-foreground">
                  agents:spawn · workstreams:write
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
            Mapped 1:1 to Rust domain enums for workstreams, agents, and roles.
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
              Form controls with subtle hairline borders and warm terracotta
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
                <code className="text-foreground">1px #E5E1D8</code>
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
                      styling, and form controls in the Warm Light theme.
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
