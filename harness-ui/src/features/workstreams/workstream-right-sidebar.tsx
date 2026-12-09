import { useCallback, useEffect, useRef, useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import {
  AlertCircle,
  ArrowLeft,
  Bot,
  Check,
  ChevronDown,
  ChevronRight,
  Copy,
  ExternalLink,
  FileCode2,
  FileText,
  Folder,
  FolderOpen,
  RefreshCw,
} from "lucide-react";

import { StatusBadge } from "@/components/status-badge";
import {
  type Agent,
  type FileEntry,
  openWorkstreamFileInIde,
  workstreamFileContentQueryOptions,
  workstreamFilesQueryOptions,
} from "@/features/workstreams/api";
import { ApiError } from "@/lib/api";
import { cn } from "@/lib/utils";

export type RightSidebarTab = "files" | "workers";

export interface FilePreviewTarget {
  kind: "shared" | "abs";
  path: string;
  line?: number;
}

export interface WorkstreamRightSidebarProps {
  workstreamId: string;
  open: boolean;
  activeTab: RightSidebarTab;
  onTabChange: (tab: RightSidebarTab) => void;
  previewTarget: FilePreviewTarget | null;
  onSelectPreview: (target: FilePreviewTarget | null) => void;
  workers: Agent[];
  selectedAgentId: string | null;
  onSelectWorker: (agentId: string) => void;
  onPreviewUnavailable?: (path: string) => void;
}

function getFileName(path: string): string {
  const parts = path.split("/").filter(Boolean);
  return parts[parts.length - 1] ?? path;
}

function DirectoryTreeLevel({
  workstreamId,
  dirPath,
  depth,
  onSelectFile,
}: {
  workstreamId: string;
  dirPath: string;
  depth: number;
  onSelectFile: (relPath: string) => void;
}) {
  const query = useQuery(workstreamFilesQueryOptions(workstreamId, dirPath));

  if (query.isPending) {
    return (
      <div
        className="flex flex-col gap-1 py-1"
        style={{ paddingLeft: `${depth * 14 + 8}px` }}
      >
        <div className="h-6 w-4/5 animate-pulse rounded bg-background/60" />
        <div className="h-6 w-3/5 animate-pulse rounded bg-background/60" />
      </div>
    );
  }

  if (query.isError) {
    return (
      <div
        className="flex items-center gap-1.5 px-2.5 py-2 text-xs text-[var(--status-crimson-fg)]"
        style={{ paddingLeft: `${depth * 14 + 10}px` }}
      >
        <AlertCircle className="size-3.5 shrink-0" />
        <span className="truncate">
          {query.error instanceof Error
            ? query.error.message
            : "Failed to load files"}
        </span>
      </div>
    );
  }

  const entries = query.data?.entries ?? [];

  if (entries.length === 0) {
    if (depth === 0) {
      return (
        <div className="flex flex-1 items-center justify-center px-4 py-12 text-xs text-muted-foreground">
          No files yet
        </div>
      );
    }
    return null;
  }

  return (
    <div className="flex flex-col gap-0.5">
      {entries.map((entry) => (
        <FileTreeRow
          key={entry.path}
          workstreamId={workstreamId}
          entry={entry}
          depth={depth}
          onSelectFile={onSelectFile}
        />
      ))}
    </div>
  );
}

function FileTreeRow({
  workstreamId,
  entry,
  depth,
  onSelectFile,
}: {
  workstreamId: string;
  entry: FileEntry;
  depth: number;
  onSelectFile: (relPath: string) => void;
}) {
  const [expanded, setExpanded] = useState(false);

  if (entry.kind === "dir") {
    return (
      <div>
        <button
          type="button"
          onClick={() => setExpanded((prev) => !prev)}
          style={{ paddingLeft: `${depth * 14 + 8}px` }}
          className="flex w-full items-center gap-1.5 rounded-md py-1.5 pr-2 text-left text-xs font-medium text-sidebar-foreground transition-colors hover:bg-background/60 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-sidebar-ring cursor-pointer"
        >
          {expanded ? (
            <ChevronDown className="size-3.5 shrink-0 text-muted-foreground" />
          ) : (
            <ChevronRight className="size-3.5 shrink-0 text-muted-foreground" />
          )}
          {expanded ? (
            <FolderOpen className="size-3.5 shrink-0 text-primary" />
          ) : (
            <Folder className="size-3.5 shrink-0 text-muted-foreground" />
          )}
          <span className="truncate">{entry.name}</span>
        </button>

        {expanded && (
          <DirectoryTreeLevel
            workstreamId={workstreamId}
            dirPath={entry.path}
            depth={depth + 1}
            onSelectFile={onSelectFile}
          />
        )}
      </div>
    );
  }

  return (
    <button
      type="button"
      onClick={() => onSelectFile(entry.path)}
      style={{ paddingLeft: `${depth * 14 + 26}px` }}
      title={entry.path}
      className="flex w-full items-center gap-1.5 rounded-md py-1.5 pr-2 text-left text-xs text-muted-foreground transition-colors hover:bg-background/60 hover:text-sidebar-foreground focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-sidebar-ring cursor-pointer"
    >
      <FileText className="size-3.5 shrink-0 text-muted-foreground" />
      <span className="truncate font-mono text-[12px]">{entry.name}</span>
    </button>
  );
}

function FilePreviewPane({
  workstreamId,
  target,
  onBack,
  onUnavailable,
}: {
  workstreamId: string;
  target: FilePreviewTarget;
  onBack: () => void;
  onUnavailable?: (path: string) => void;
}) {
  const [copied, setCopied] = useState(false);
  const [ideError, setIdeError] = useState<string | null>(null);
  const highlightedLineRef = useRef<HTMLDivElement | null>(null);
  const handledErrorKeyRef = useRef<string | null>(null);

  const queryTarget =
    target.kind === "shared"
      ? ({ kind: "shared", path: target.path } as const)
      : ({ kind: "abs", absPath: target.path } as const);

  const contentQuery = useQuery(
    workstreamFileContentQueryOptions(workstreamId, queryTarget)
  );

  const openIdeMutation = useMutation({
    mutationFn: (absPath: string) =>
      openWorkstreamFileInIde(workstreamId, {
        abs_path: absPath,
        line: target.line,
      }),
    onError: (err) => {
      setIdeError(err instanceof Error ? err.message : "Failed to open in IDE");
    },
    onSuccess: () => {
      setIdeError(null);
    },
  });

  useEffect(() => {
    setIdeError(null);
    setCopied(false);
    handledErrorKeyRef.current = null;
  }, [target.kind, target.path, target.line]);

  useEffect(() => {
    if (!copied) return;
    const timer = window.setTimeout(() => setCopied(false), 1500);
    return () => window.clearTimeout(timer);
  }, [copied]);

  useEffect(() => {
    if (
      contentQuery.isError &&
      target.kind === "abs" &&
      contentQuery.error instanceof ApiError &&
      (contentQuery.error.status === 400 || contentQuery.error.status === 404)
    ) {
      const key = `${target.kind}:${target.path}`;
      if (handledErrorKeyRef.current !== key) {
        handledErrorKeyRef.current = key;
        onUnavailable?.(target.path);
      }
    }
  }, [
    contentQuery.isError,
    contentQuery.error,
    target.kind,
    target.path,
    onUnavailable,
  ]);

  const data = contentQuery.data;
  const lines = data?.content !== null && data?.content !== undefined
    ? data.content.split("\n")
    : [];

  useEffect(() => {
    if (!target.line || !highlightedLineRef.current) return;
    highlightedLineRef.current.scrollIntoView({
      block: "center",
      behavior: "smooth",
    });
  }, [target.line, data?.abs_path]);

  const displayName = getFileName(data?.path || target.path);
  const copyValue = data?.abs_path ?? target.path;

  function handleCopyPath() {
    void navigator.clipboard?.writeText(copyValue).then(() => {
      setCopied(true);
    });
  }

  return (
    <div className="flex min-h-0 flex-1 flex-col">
      <div className="flex items-center gap-1.5 border-b border-sidebar-border px-2.5 py-2">
        <button
          type="button"
          onClick={onBack}
          aria-label="Back to files"
          title="Back to files"
          className="inline-flex size-6 shrink-0 items-center justify-center rounded-md text-muted-foreground transition-colors hover:bg-background/70 hover:text-sidebar-foreground focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-sidebar-ring cursor-pointer"
        >
          <ArrowLeft className="size-3.5" />
        </button>

        <div className="flex min-w-0 flex-1 items-center gap-1.5">
          <FileCode2 className="size-3.5 shrink-0 text-muted-foreground" />
          <span
            title={data?.path || target.path}
            className="truncate font-mono text-xs font-medium text-sidebar-foreground"
          >
            {displayName}
          </span>
          {data?.root === "repo" && (
            <span className="shrink-0 rounded border border-border bg-card px-1.5 py-0.5 font-mono text-[10px] text-muted-foreground">
              repo
            </span>
          )}
        </div>

        <button
          type="button"
          onClick={handleCopyPath}
          aria-label="Copy path"
          title={copied ? "Copied" : "Copy path"}
          className="inline-flex size-6 shrink-0 items-center justify-center rounded-md text-muted-foreground transition-colors hover:bg-background/70 hover:text-sidebar-foreground focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-sidebar-ring cursor-pointer"
        >
          {copied ? (
            <Check className="size-3.5 text-[var(--status-sage-fg)]" />
          ) : (
            <Copy className="size-3.5" />
          )}
        </button>

        <button
          type="button"
          disabled={!data?.abs_path || openIdeMutation.isPending}
          onClick={() => {
            if (data?.abs_path) {
              openIdeMutation.mutate(data.abs_path);
            }
          }}
          className="inline-flex h-6 shrink-0 items-center gap-1 rounded-md border border-border bg-card px-2 text-[11px] font-medium text-foreground transition-colors hover:bg-accent focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-sidebar-ring disabled:opacity-50 cursor-pointer"
        >
          <ExternalLink className="size-3 shrink-0" />
          <span>Open in IDE</span>
        </button>
      </div>

      {ideError && (
        <div className="flex items-center gap-1.5 border-b border-[var(--status-crimson-border)] bg-[var(--status-crimson-bg)] px-3 py-1.5 text-[11px] text-[var(--status-crimson-fg)]">
          <AlertCircle className="size-3 shrink-0" />
          <span className="truncate">{ideError}</span>
        </div>
      )}

      {data?.truncated && (
        <div className="border-b border-[var(--status-amber-border)] bg-[var(--status-amber-bg)] px-3 py-1.5 text-[11px] font-medium text-[var(--status-amber-fg)]">
          Truncated at 512 KiB
        </div>
      )}

      {contentQuery.isPending ? (
        <div className="flex flex-1 flex-col gap-2 p-3">
          <div className="h-3.5 w-3/4 animate-pulse rounded bg-background/60" />
          <div className="h-3.5 w-full animate-pulse rounded bg-background/60" />
          <div className="h-3.5 w-2/3 animate-pulse rounded bg-background/60" />
          <div className="h-3.5 w-5/6 animate-pulse rounded bg-background/60" />
        </div>
      ) : contentQuery.isError ? (
        <div className="flex flex-1 items-center justify-center p-4 text-center">
          <div className="flex flex-col items-center gap-2 text-xs text-[var(--status-crimson-fg)]">
            <AlertCircle className="size-4" />
            <span>
              {contentQuery.error instanceof Error
                ? contentQuery.error.message
                : "Failed to load file"}
            </span>
          </div>
        </div>
      ) : data?.is_binary ? (
        <div className="flex flex-1 items-center justify-center p-4 text-xs text-muted-foreground">
          Binary file
        </div>
      ) : (
        <div className="min-h-0 flex-1 overflow-auto bg-background/70 py-2 font-mono text-[11.5px] leading-5">
          <div className="min-w-max">
            {lines.map((lineText, idx) => {
              const lineNum = idx + 1;
              const isHighlighted = target.line === lineNum;
              return (
                <div
                  key={lineNum}
                  ref={isHighlighted ? highlightedLineRef : undefined}
                  data-line={lineNum}
                  className={cn(
                    "flex px-2",
                    isHighlighted && "bg-primary/15"
                  )}
                >
                  <span className="mr-3 w-8 shrink-0 select-none text-right text-[11px] tabular-nums text-muted-foreground/70">
                    {lineNum}
                  </span>
                  <span className="whitespace-pre text-foreground">
                    {lineText.length > 0 ? lineText : " "}
                  </span>
                </div>
              );
            })}
          </div>
        </div>
      )}
    </div>
  );
}

const RIGHT_SIDEBAR_WIDTH_STORAGE_KEY = "harness.rightSidebarWidth";
const DEFAULT_RIGHT_SIDEBAR_WIDTH = 384;
const MIN_RIGHT_SIDEBAR_WIDTH = 280;
const MAX_RIGHT_SIDEBAR_WIDTH = 640;

function getMaxRightSidebarWidth(): number {
  if (typeof window === "undefined") return MAX_RIGHT_SIDEBAR_WIDTH;
  return Math.max(
    MIN_RIGHT_SIDEBAR_WIDTH,
    Math.min(MAX_RIGHT_SIDEBAR_WIDTH, Math.floor(window.innerWidth * 0.5))
  );
}

function clampRightSidebarWidth(width: number): number {
  const max = getMaxRightSidebarWidth();
  return Math.min(max, Math.max(MIN_RIGHT_SIDEBAR_WIDTH, Math.round(width)));
}

function readInitialRightSidebarWidth(): number {
  if (typeof window === "undefined") return DEFAULT_RIGHT_SIDEBAR_WIDTH;
  try {
    const raw = window.localStorage.getItem(RIGHT_SIDEBAR_WIDTH_STORAGE_KEY);
    if (raw === null) return DEFAULT_RIGHT_SIDEBAR_WIDTH;
    const parsed = Number(raw);
    if (!Number.isFinite(parsed)) return DEFAULT_RIGHT_SIDEBAR_WIDTH;
    return clampRightSidebarWidth(parsed);
  } catch {
    return DEFAULT_RIGHT_SIDEBAR_WIDTH;
  }
}

function persistRightSidebarWidth(width: number): void {
  try {
    window.localStorage.setItem(RIGHT_SIDEBAR_WIDTH_STORAGE_KEY, String(width));
  } catch {
    // Ignore storage write errors.
  }
}

export function WorkstreamRightSidebar({
  workstreamId,
  open,
  activeTab,
  onTabChange,
  previewTarget,
  onSelectPreview,
  workers,
  selectedAgentId,
  onSelectWorker,
  onPreviewUnavailable,
}: WorkstreamRightSidebarProps) {
  const queryClient = useQueryClient();
  const [width, setWidth] = useState<number>(readInitialRightSidebarWidth);
  const [isDragging, setIsDragging] = useState(false);
  const widthRef = useRef(width);
  widthRef.current = width;
  const cleanupDragRef = useRef<(() => void) | null>(null);

  useEffect(() => {
    function handleWindowResize() {
      setWidth((prev) => clampRightSidebarWidth(prev));
    }
    window.addEventListener("resize", handleWindowResize, { passive: true });
    return () => {
      window.removeEventListener("resize", handleWindowResize);
      cleanupDragRef.current?.();
    };
  }, []);

  const handleResizePointerDown = useCallback(
    (event: React.PointerEvent<HTMLDivElement>) => {
      if (event.button !== 0) return;
      event.preventDefault();
      cleanupDragRef.current?.();

      const startX = event.clientX;
      const startWidth = widthRef.current;
      const prevUserSelect = document.body.style.userSelect;
      const prevCursor = document.body.style.cursor;

      setIsDragging(true);
      document.body.style.userSelect = "none";
      document.body.style.cursor = "col-resize";

      function handlePointerMove(moveEvent: PointerEvent) {
        const nextWidth = clampRightSidebarWidth(
          startWidth + (startX - moveEvent.clientX)
        );
        widthRef.current = nextWidth;
        setWidth(nextWidth);
      }

      function cleanup() {
        window.removeEventListener("pointermove", handlePointerMove);
        window.removeEventListener("pointerup", handlePointerEnd);
        window.removeEventListener("pointercancel", handlePointerEnd);
        document.body.style.userSelect = prevUserSelect;
        document.body.style.cursor = prevCursor;
        cleanupDragRef.current = null;
      }

      function handlePointerEnd() {
        cleanup();
        setIsDragging(false);
        persistRightSidebarWidth(widthRef.current);
      }

      cleanupDragRef.current = cleanup;
      window.addEventListener("pointermove", handlePointerMove);
      window.addEventListener("pointerup", handlePointerEnd);
      window.addEventListener("pointercancel", handlePointerEnd);
    },
    []
  );

  const handleResizeDoubleClick = useCallback(() => {
    const resetWidth = clampRightSidebarWidth(DEFAULT_RIGHT_SIDEBAR_WIDTH);
    widthRef.current = resetWidth;
    setWidth(resetWidth);
    persistRightSidebarWidth(resetWidth);
  }, []);

  if (!open) {
    return null;
  }

  function handleRefreshFiles() {
    void queryClient.invalidateQueries({
      queryKey: ["workstreams", workstreamId, "files"],
    });
  }

  return (
    <aside
      data-slot="workstream-right-sidebar"
      style={{ width: `${width}px` }}
      className="sticky top-0 flex h-screen shrink-0 flex-col border-l border-sidebar-border bg-sidebar text-sidebar-foreground"
    >
      <div
        role="separator"
        aria-orientation="vertical"
        aria-label="Resize sidebar"
        aria-valuenow={width}
        aria-valuemin={MIN_RIGHT_SIDEBAR_WIDTH}
        aria-valuemax={getMaxRightSidebarWidth()}
        title="Drag to resize, double-click to reset"
        data-slot="right-sidebar-resize-handle"
        onPointerDown={handleResizePointerDown}
        onDoubleClick={handleResizeDoubleClick}
        className={cn(
          "absolute inset-y-0 -left-[3px] z-30 w-1.5 touch-none select-none cursor-col-resize transition-colors hover:bg-primary/40",
          isDragging && "bg-primary/60"
        )}
      />

      <div className="flex h-12 shrink-0 items-center justify-between gap-2 border-b border-border px-3">
        <div
          role="tablist"
          aria-label="Workstream sidebar"
          className="inline-flex rounded-md bg-background/60 p-0.5 ring-1 ring-sidebar-border"
        >
          <button
            type="button"
            role="tab"
            aria-selected={activeTab === "files"}
            onClick={() => onTabChange("files")}
            className={cn(
              "inline-flex items-center gap-1.5 rounded px-2.5 py-1 text-xs font-medium transition-colors cursor-pointer",
              activeTab === "files"
                ? "bg-card text-foreground shadow-xs"
                : "text-muted-foreground hover:text-sidebar-foreground"
            )}
          >
            <span>Files</span>
          </button>

          <button
            type="button"
            role="tab"
            aria-selected={activeTab === "workers"}
            onClick={() => onTabChange("workers")}
            className={cn(
              "inline-flex items-center gap-1.5 rounded px-2.5 py-1 text-xs font-medium transition-colors cursor-pointer",
              activeTab === "workers"
                ? "bg-card text-foreground shadow-xs"
                : "text-muted-foreground hover:text-sidebar-foreground"
            )}
          >
            <span>Workers</span>
            {workers.length > 0 && (
              <span className="rounded-full bg-muted px-1.5 text-[10px] font-medium tabular-nums text-muted-foreground">
                {workers.length}
              </span>
            )}
          </button>
        </div>

        {activeTab === "files" && previewTarget === null && (
          <button
            type="button"
            onClick={handleRefreshFiles}
            aria-label="Refresh files"
            title="Refresh files"
            className="inline-flex size-7 items-center justify-center rounded-md text-muted-foreground transition-colors hover:bg-background/70 hover:text-sidebar-foreground focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-sidebar-ring cursor-pointer"
          >
            <RefreshCw className="size-3.5" />
          </button>
        )}
      </div>

      {activeTab === "files" ? (
        previewTarget ? (
          <FilePreviewPane
            workstreamId={workstreamId}
            target={previewTarget}
            onBack={() => onSelectPreview(null)}
            onUnavailable={onPreviewUnavailable}
          />
        ) : (
          <div className="flex min-h-0 flex-1 flex-col overflow-y-auto p-2">
            <DirectoryTreeLevel
              workstreamId={workstreamId}
              dirPath=""
              depth={0}
              onSelectFile={(relPath) =>
                onSelectPreview({ kind: "shared", path: relPath })
              }
            />
          </div>
        )
      ) : (
        <div className="flex min-h-0 flex-1 flex-col overflow-y-auto p-2">
          {workers.length === 0 ? (
            <div className="flex flex-1 items-center justify-center px-4 py-12 text-xs text-muted-foreground">
              No workers yet
            </div>
          ) : (
            <div className="flex flex-col gap-1">
              {workers.map((worker) => {
                const isSelected = selectedAgentId === worker.id;
                return (
                  <button
                    key={worker.id}
                    type="button"
                    onClick={() => onSelectWorker(worker.id)}
                    className={cn(
                      "flex w-full items-center justify-between gap-2 rounded-md px-2.5 py-2 text-left text-xs transition-colors focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-sidebar-ring cursor-pointer",
                      isSelected
                        ? "bg-card text-foreground shadow-xs ring-1 ring-border"
                        : "text-sidebar-foreground hover:bg-background/60"
                    )}
                  >
                    <span className="flex min-w-0 items-center gap-2">
                      <Bot className="size-3.5 shrink-0 text-muted-foreground" />
                      <span className="truncate font-medium">
                        {worker.name}
                      </span>
                    </span>
                    <StatusBadge
                      status={worker.status}
                      className="px-2 py-0 text-[11px]"
                    />
                  </button>
                );
              })}
            </div>
          )}
        </div>
      )}
    </aside>
  );
}
