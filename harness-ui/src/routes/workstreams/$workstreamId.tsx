import { createFileRoute, Link } from "@tanstack/react-router";
import { ArrowLeft } from "lucide-react";

import { StatusBadge } from "@/components/status-badge";
import { Button } from "@/components/ui/button";
import {
  Card,
  CardContent,
  CardDescription,
  CardHeader,
  CardTitle,
} from "@/components/ui/card";
import { Separator } from "@/components/ui/separator";

export const Route = createFileRoute("/workstreams/$workstreamId")({
  component: WorkstreamDetailPlaceholderPage,
});

function WorkstreamDetailPlaceholderPage() {
  const { workstreamId } = Route.useParams();

  return (
    <div className="flex flex-col gap-6">
      <div className="flex flex-col gap-3">
        <div>
          <Button variant="ghost" size="sm" className="-ml-2.5" asChild>
            <Link to="/workstreams">
              <ArrowLeft className="size-4" />
              Back to Workstreams
            </Link>
          </Button>
        </div>

        <header className="flex flex-wrap items-center justify-between gap-3">
          <div>
            <p className="text-xs font-medium uppercase tracking-wider text-muted-foreground">
              Workstream Detail
            </p>
            <h1 className="mt-1 font-mono text-xl font-semibold tracking-tight text-foreground">
              {workstreamId}
            </h1>
          </div>
          <StatusBadge status="active" />
        </header>
      </div>

      <Separator />

      <Card>
        <CardHeader>
          <CardTitle>Typed route placeholder</CardTitle>
          <CardDescription>
            Resolved from file route{" "}
            <code className="rounded bg-muted px-1.5 py-0.5 text-xs text-foreground">
              /workstreams/$workstreamId
            </code>
            .
          </CardDescription>
        </CardHeader>
        <CardContent className="flex flex-col gap-4">
          <div className="grid gap-3 rounded-md border border-border bg-background p-4 text-xs sm:grid-cols-2">
            <div className="flex flex-col gap-1">
              <span className="text-muted-foreground">workstreamId param</span>
              <code className="font-medium text-foreground">{workstreamId}</code>
            </div>
            <div className="flex flex-col gap-1">
              <span className="text-muted-foreground">Planned API source</span>
              <code className="font-medium text-foreground">
                GET /api/workstreams/{workstreamId}
              </code>
            </div>
          </div>
          <p className="text-sm text-muted-foreground">
            Agent list, workspace metadata, and lifecycle controls will be wired
            here once the workstreams API integration task begins.
          </p>
        </CardContent>
      </Card>
    </div>
  );
}
