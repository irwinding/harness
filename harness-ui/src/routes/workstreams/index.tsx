import { useState } from "react";
import { createFileRoute, useNavigate } from "@tanstack/react-router";
import { Layers, Plus } from "lucide-react";

import { Button } from "@/components/ui/button";
import {
  Card,
  CardDescription,
  CardFooter,
  CardHeader,
  CardTitle,
} from "@/components/ui/card";
import { Separator } from "@/components/ui/separator";
import { CreateWorkstreamDialog } from "@/features/workstreams/create-workstream-dialog";

export const Route = createFileRoute("/workstreams/")({
  component: WorkstreamsLandingPage,
});

function WorkstreamsLandingPage() {
  const [createOpen, setCreateOpen] = useState(false);
  const navigate = useNavigate();

  return (
    <div className="flex flex-col gap-6">
      <header className="flex flex-col gap-1.5">
        <h1 className="text-2xl font-semibold tracking-tight text-foreground">
          Workstreams
        </h1>
        <p className="text-sm text-muted-foreground">
          Isolated workspaces coordinating orchestrator and worker agents.
        </p>
      </header>

      <Separator />

      <Card className="border-dashed bg-card">
        <CardHeader>
          <div className="flex items-center gap-3">
            <div className="flex size-10 shrink-0 items-center justify-center rounded-md border border-border bg-muted text-muted-foreground">
              <Layers className="size-5" />
            </div>
            <div>
              <CardTitle>Select or create a workstream</CardTitle>
              <CardDescription className="mt-1">
                Choose a workstream from the left sidebar to inspect its
                workspace, or create a new one.
              </CardDescription>
            </div>
          </div>
        </CardHeader>
        <CardFooter className="border-t border-border pt-4">
          <Button size="sm" onClick={() => setCreateOpen(true)}>
            <Plus className="size-4" />
            New Workstream
          </Button>
        </CardFooter>
      </Card>

      <CreateWorkstreamDialog
        open={createOpen}
        onOpenChange={setCreateOpen}
        onCreated={(created) => {
          void navigate({
            to: "/workstreams/$workstreamId",
            params: { workstreamId: created.workstream.id },
          });
        }}
      />
    </div>
  );
}
