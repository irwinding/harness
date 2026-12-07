import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { Archive, Copy, Pencil } from "lucide-react";

import type { Workstream } from "./api";

export interface WorkstreamContextMenuProps {
  workstream: Workstream;
  x: number;
  y: number;
  onClose: () => void;
  onRename: (workstream: Workstream) => void;
  onCopySessionId: (workstream: Workstream) => void;
  onArchive: (workstream: Workstream) => void;
}

const VIEWPORT_PADDING = 8;

export function WorkstreamContextMenu({
  workstream,
  x,
  y,
  onClose,
  onRename,
  onCopySessionId,
  onArchive,
}: WorkstreamContextMenuProps) {
  const menuRef = useRef<HTMLDivElement | null>(null);
  const [position, setPosition] = useState({ left: x, top: y });

  useLayoutEffect(() => {
    const el = menuRef.current;
    if (!el) {
      return;
    }
    const rect = el.getBoundingClientRect();
    const maxLeft = Math.max(
      VIEWPORT_PADDING,
      window.innerWidth - rect.width - VIEWPORT_PADDING
    );
    const maxTop = Math.max(
      VIEWPORT_PADDING,
      window.innerHeight - rect.height - VIEWPORT_PADDING
    );
    setPosition({
      left: Math.min(Math.max(VIEWPORT_PADDING, x), maxLeft),
      top: Math.min(Math.max(VIEWPORT_PADDING, y), maxTop),
    });
  }, [x, y]);

  useEffect(() => {
    const firstItem = menuRef.current?.querySelector<HTMLButtonElement>(
      '[role="menuitem"]'
    );
    firstItem?.focus();
  }, [workstream.id]);

  useEffect(() => {
    function handlePointerDown(event: PointerEvent) {
      if (
        menuRef.current &&
        event.target instanceof Node &&
        !menuRef.current.contains(event.target)
      ) {
        onClose();
      }
    }

    function handleKeyDown(event: KeyboardEvent) {
      if (event.key === "Escape") {
        event.preventDefault();
        onClose();
        return;
      }

      if (
        event.key === "ArrowDown" ||
        event.key === "ArrowUp" ||
        event.key === "Home" ||
        event.key === "End"
      ) {
        const items = Array.from(
          menuRef.current?.querySelectorAll<HTMLButtonElement>(
            '[role="menuitem"]'
          ) ?? []
        );
        if (items.length === 0) {
          return;
        }
        event.preventDefault();
        const currentIdx = items.findIndex(
          (item) => item === document.activeElement
        );
        let nextIdx = 0;
        if (event.key === "Home") {
          nextIdx = 0;
        } else if (event.key === "End") {
          nextIdx = items.length - 1;
        } else if (event.key === "ArrowDown") {
          nextIdx = currentIdx < 0 ? 0 : (currentIdx + 1) % items.length;
        } else {
          nextIdx =
            currentIdx < 0
              ? items.length - 1
              : (currentIdx - 1 + items.length) % items.length;
        }
        items[nextIdx]?.focus();
      }
    }

    function handleViewportChange() {
      onClose();
    }

    window.addEventListener("pointerdown", handlePointerDown);
    window.addEventListener("keydown", handleKeyDown);
    window.addEventListener("resize", handleViewportChange);
    window.addEventListener("scroll", handleViewportChange, true);

    return () => {
      window.removeEventListener("pointerdown", handlePointerDown);
      window.removeEventListener("keydown", handleKeyDown);
      window.removeEventListener("resize", handleViewportChange);
      window.removeEventListener("scroll", handleViewportChange, true);
    };
  }, [onClose]);

  return (
    <div
      ref={menuRef}
      role="menu"
      aria-label={`Actions for ${workstream.name}`}
      style={{ left: position.left, top: position.top }}
      onContextMenu={(event) => event.preventDefault()}
      className="fixed z-50 min-w-48 rounded-md border border-border bg-popover p-1 text-popover-foreground shadow-lg"
    >
      <button
        type="button"
        role="menuitem"
        onClick={() => {
          onClose();
          onRename(workstream);
        }}
        className="flex w-full items-center gap-2.5 rounded-sm px-2.5 py-1.5 text-left text-xs font-medium text-popover-foreground outline-none transition-colors hover:bg-accent hover:text-accent-foreground focus-visible:bg-accent focus-visible:text-accent-foreground cursor-pointer"
      >
        <Pencil className="size-3.5 shrink-0 text-muted-foreground" />
        <span>Rename</span>
      </button>

      <button
        type="button"
        role="menuitem"
        onClick={() => {
          onClose();
          onCopySessionId(workstream);
        }}
        className="flex w-full items-center gap-2.5 rounded-sm px-2.5 py-1.5 text-left text-xs font-medium text-popover-foreground outline-none transition-colors hover:bg-accent hover:text-accent-foreground focus-visible:bg-accent focus-visible:text-accent-foreground cursor-pointer"
      >
        <Copy className="size-3.5 shrink-0 text-muted-foreground" />
        <span>Copy session ID</span>
      </button>

      <div role="separator" className="my-1 border-t border-border" />

      <button
        type="button"
        role="menuitem"
        onClick={() => {
          onClose();
          onArchive(workstream);
        }}
        className="flex w-full items-center gap-2.5 rounded-sm px-2.5 py-1.5 text-left text-xs font-medium text-[var(--status-crimson-fg)] outline-none transition-colors hover:bg-[var(--status-crimson-bg)] focus-visible:bg-[var(--status-crimson-bg)] cursor-pointer"
      >
        <Archive className="size-3.5 shrink-0" />
        <span>Archive</span>
      </button>
    </div>
  );
}
