import { createFileRoute, Link } from "@tanstack/react-router";
import { ArrowRight, Layers, Palette } from "lucide-react";

import { StatusBadge } from "@/components/status-badge";
import { Button } from "@/components/ui/button";
import {
  Card,
  CardContent,
  CardDescription,
  CardFooter,
  CardHeader,
  CardTitle,
} from "@/components/ui/card";
import { Separator } from "@/components/ui/separator";

export const Route = createFileRoute("/workstreams/")({
  component: WorkstreamsPlaceholderPage,
});

function WorkstreamsPlaceholderPage() {
  return (
    <div className="flex flex-col gap-6">
      <header className="flex flex-col gap-1.5 sm:flex-row sm:items-end sm:justify-between">
        <div>
          <h1 className="text-2xl font-semibold tracking-tight text-foreground">
            Workstreams
          </h1>
          <p className="mt-1 text-sm text-muted-foreground">
            Isolated workspaces coordinating orchestrator and worker agents.
          </p>
        </div>
        <div className="flex items-center gap-2">
          <Button variant="outline" asChild>
            <Link to="/design-system">
              <Palette className="size-4" />
              Design System
            </Link>
          </Button>
        </div>
      </header>

      <Separator />

      <Card className="border-dashed bg-card">
        <CardHeader>
          <div className="flex items-center justify-between gap-3">
            <div className="flex items-center gap-2.5">
              <div className="flex size-9 items-center justify-center rounded-md border border-border bg-muted text-muted-foreground">
                <Layers className="size-4" />
              </div>
              <div>
                <CardTitle>Ready for live API wiring</CardTitle>
                <CardDescription className="mt-0.5">
                  This view is a clean placeholder while the design system and
                  router foundation are put in place.
                </CardDescription>
              </div>
            </div>
            <StatusBadge status="idle" />
          </div>
        </CardHeader>

        <CardContent className="flex flex-col gap-4">
          <p className="text-sm leading-relaxed text-muted-foreground">
            In the next milestone, this list will query{" "}
            <code className="rounded bg-muted px-1.5 py-0.5 text-xs text-foreground">
              GET /api/workstreams
            </code>{" "}
            and support creating, inspecting, and archiving workstreams along
            with their attached agents.
          </p>

          <div className="grid gap-3 rounded-md border border-border bg-background p-4 text-xs sm:grid-cols-3">
            <div className="flex flex-col gap-1">
              <span className="text-muted-foreground">Endpoint</span>
              <code className="font-medium text-foreground">
                /api/workstreams
              </code>
            </div>
            <div className="flex flex-col gap-1">
              <span className="text-muted-foreground">Required permission</span>
              <code className="font-medium text-foreground">
                workstreams:read
              </code>
            </div>
            <div className="flex flex-col gap-1">
              <span className="text-muted-foreground">Detail route</span>
              <code className="font-medium text-foreground">
                /workstreams/$workstreamId
              </code>
            </div>
          </div>
        </CardContent>

        <CardFooter className="justify-between border-t border-border pt-4">
          <span className="text-xs text-muted-foreground">
            Inspect the typed parameter route with a sample workstream ID.
          </span>
          <Button size="sm" variant="secondary" asChild>
            <Link
              to="/workstreams/$workstreamId"
              params={{ workstreamId: "ws_01jq8k2m4n6p8r0t2v" }}
            >
              Preview detail route
              <ArrowRight className="size-3.5" />
            </Link>
          </Button>
        </CardFooter>
      </Card>
    </div>
  );
}
