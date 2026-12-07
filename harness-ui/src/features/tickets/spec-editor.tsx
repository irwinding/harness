import { useEffect, useRef, useState } from "react";
import Placeholder from "@tiptap/extension-placeholder";
import TaskItem from "@tiptap/extension-task-item";
import TaskList from "@tiptap/extension-task-list";
import { EditorContent, useEditor } from "@tiptap/react";
import StarterKit from "@tiptap/starter-kit";
import {
  Bold,
  Check,
  Code,
  Code2,
  Copy,
  Download,
  FileCode2,
  Heading1,
  Heading2,
  Heading3,
  Italic,
  List,
  ListChecks,
  ListOrdered,
  Loader2,
  Quote,
  Save,
  Strikethrough,
  Type,
} from "lucide-react";
import { Markdown, type MarkdownStorage } from "tiptap-markdown";

import { Button } from "@/components/ui/button";
import { cn } from "@/lib/utils";

type EditorFont = "sans" | "serif" | "mono";
type EditorTextSize = "sm" | "base" | "lg";
type EditorViewMode = "rich" | "markdown";

const FONT_STORAGE_KEY = "harness.specEditor.font";
const SIZE_STORAGE_KEY = "harness.specEditor.size";

function readStoredFont(): EditorFont {
  if (typeof window === "undefined") return "sans";
  const raw = window.localStorage.getItem(FONT_STORAGE_KEY);
  return raw === "serif" || raw === "mono" || raw === "sans" ? raw : "sans";
}

function readStoredSize(): EditorTextSize {
  if (typeof window === "undefined") return "base";
  const raw = window.localStorage.getItem(SIZE_STORAGE_KEY);
  return raw === "sm" || raw === "lg" || raw === "base" ? raw : "base";
}

function getMarkdownFromEditor(
  editor: ReturnType<typeof useEditor>
): string {
  if (!editor) return "";
  const storage = editor.storage as unknown as {
    markdown?: MarkdownStorage;
  };
  return storage.markdown?.getMarkdown() ?? "";
}

export interface SpecEditorProps {
  ticketKey: string;
  value: string;
  onChange: (nextMarkdown: string) => void;
  onSave: () => void;
  isDirty: boolean;
  isSaving: boolean;
  saveError?: string | null;
}

export function SpecEditor({
  ticketKey,
  value,
  onChange,
  onSave,
  isDirty,
  isSaving,
  saveError,
}: SpecEditorProps) {
  const [viewMode, setViewMode] = useState<EditorViewMode>("rich");
  const [font, setFont] = useState<EditorFont>(readStoredFont);
  const [textSize, setTextSize] = useState<EditorTextSize>(readStoredSize);
  const [copied, setCopied] = useState(false);

  const lastEmittedRef = useRef<string>(value);
  const isApplyingExternalRef = useRef(false);

  const editor = useEditor({
    extensions: [
      StarterKit.configure({
        heading: { levels: [1, 2, 3] },
      }),
      TaskList,
      TaskItem.configure({ nested: true }),
      Placeholder.configure({
        placeholder:
          "Write the specification in rich text or Markdown... Use # headings, - [ ] checklists, and ``` code blocks.",
      }),
      Markdown.configure({
        html: false,
        tightLists: true,
        bulletListMarker: "-",
        transformPastedText: true,
        transformCopiedText: true,
      }),
    ],
    content: value,
    editorProps: {
      attributes: {
        class: "spec-prose outline-none min-h-[380px] px-6 py-5",
      },
    },
    onUpdate: ({ editor: currentEditor }) => {
      if (isApplyingExternalRef.current) return;
      const md = getMarkdownFromEditor(currentEditor);
      lastEmittedRef.current = md;
      onChange(md);
    },
  });

  // Sync external value changes (e.g., switching tickets) into TipTap
  useEffect(() => {
    if (!editor) return;
    if (value === lastEmittedRef.current) return;
    lastEmittedRef.current = value;
    isApplyingExternalRef.current = true;
    editor.commands.setContent(value);
    isApplyingExternalRef.current = false;
  }, [editor, value]);

  useEffect(() => {
    window.localStorage.setItem(FONT_STORAGE_KEY, font);
  }, [font]);

  useEffect(() => {
    window.localStorage.setItem(SIZE_STORAGE_KEY, textSize);
  }, [textSize]);

  function handleSwitchMode(nextMode: EditorViewMode) {
    if (nextMode === viewMode) return;
    if (nextMode === "markdown" && editor) {
      const md = getMarkdownFromEditor(editor);
      if (md !== value) {
        lastEmittedRef.current = md;
        onChange(md);
      }
    } else if (nextMode === "rich" && editor) {
      lastEmittedRef.current = value;
      isApplyingExternalRef.current = true;
      editor.commands.setContent(value);
      isApplyingExternalRef.current = false;
    }
    setViewMode(nextMode);
  }

  async function handleCopyMarkdown() {
    const md = viewMode === "rich" ? getMarkdownFromEditor(editor) : value;
    try {
      await navigator.clipboard.writeText(md);
      setCopied(true);
      window.setTimeout(() => setCopied(false), 1800);
    } catch {
      // Ignore clipboard permission errors in restricted contexts
    }
  }

  function handleExportMarkdown() {
    const md = viewMode === "rich" ? getMarkdownFromEditor(editor) : value;
    const blob = new Blob([md], { type: "text/markdown;charset=utf-8" });
    const url = URL.createObjectURL(blob);
    const anchor = document.createElement("a");
    anchor.href = url;
    anchor.download = `${ticketKey}.md`;
    document.body.appendChild(anchor);
    anchor.click();
    anchor.remove();
    URL.revokeObjectURL(url);
  }

  const fontClass =
    font === "serif"
      ? "font-serif"
      : font === "mono"
        ? "font-mono"
        : "font-sans";

  const sizeClass =
    textSize === "sm"
      ? "spec-size-sm"
      : textSize === "lg"
        ? "spec-size-lg"
        : "spec-size-base";

  return (
    <div className="flex flex-col overflow-hidden rounded-lg border border-border bg-card shadow-xs">
      {/* Top control bar: Rich/Markdown toggle, Typography, Actions */}
      <div className="flex flex-wrap items-center justify-between gap-2 border-b border-border bg-muted/40 px-3 py-2">
        <div className="flex flex-wrap items-center gap-2">
          {/* View mode segmented toggle */}
          <div
            role="group"
            aria-label="Editor view mode"
            className="inline-flex rounded-md border border-border bg-background p-0.5"
          >
            <button
              type="button"
              onClick={() => handleSwitchMode("rich")}
              className={cn(
                "inline-flex items-center gap-1.5 rounded-sm px-2.5 py-1 text-xs font-medium transition-colors cursor-pointer",
                viewMode === "rich"
                  ? "bg-card text-foreground shadow-xs ring-1 ring-border"
                  : "text-muted-foreground hover:text-foreground"
              )}
            >
              <Type className="size-3.5" />
              Rich
            </button>
            <button
              type="button"
              onClick={() => handleSwitchMode("markdown")}
              className={cn(
                "inline-flex items-center gap-1.5 rounded-sm px-2.5 py-1 text-xs font-medium transition-colors cursor-pointer",
                viewMode === "markdown"
                  ? "bg-card text-foreground shadow-xs ring-1 ring-border"
                  : "text-muted-foreground hover:text-foreground"
              )}
            >
              <FileCode2 className="size-3.5" />
              Markdown
            </button>
          </div>

          {/* Document-level typography controls */}
          <div className="flex items-center gap-1.5">
            <select
              aria-label="Document font"
              value={font}
              onChange={(e) => setFont(e.target.value as EditorFont)}
              className="h-7 rounded-md border border-border bg-background px-2 text-xs text-foreground outline-none focus-visible:ring-2 focus-visible:ring-ring/40"
            >
              <option value="sans">Font: Sans</option>
              <option value="serif">Font: Serif</option>
              <option value="mono">Font: Mono</option>
            </select>

            <select
              aria-label="Document text size"
              value={textSize}
              onChange={(e) => setTextSize(e.target.value as EditorTextSize)}
              className="h-7 rounded-md border border-border bg-background px-2 text-xs text-foreground outline-none focus-visible:ring-2 focus-visible:ring-ring/40"
            >
              <option value="sm">Size: Small</option>
              <option value="base">Size: Default</option>
              <option value="lg">Size: Large</option>
            </select>
          </div>
        </div>

        <div className="flex items-center gap-1.5">
          <span className="mr-1 text-xs text-muted-foreground">
            {isSaving ? (
              "Saving..."
            ) : isDirty ? (
              <span className="text-[var(--status-amber-fg)]">Unsaved</span>
            ) : (
              "Saved"
            )}
          </span>

          <Button
            type="button"
            variant="ghost"
            size="sm"
            onClick={() => void handleCopyMarkdown()}
            title="Copy Markdown"
            className="h-7 px-2 text-xs"
          >
            {copied ? (
              <Check className="size-3.5 text-[var(--status-sage-fg)]" />
            ) : (
              <Copy className="size-3.5" />
            )}
            {copied ? "Copied" : "Copy MD"}
          </Button>

          <Button
            type="button"
            variant="ghost"
            size="sm"
            onClick={handleExportMarkdown}
            title={`Export ${ticketKey}.md`}
            className="h-7 px-2 text-xs"
          >
            <Download className="size-3.5" />
            Export .md
          </Button>

          <Button
            type="button"
            size="sm"
            onClick={onSave}
            disabled={isSaving || !isDirty}
            title="Save (Cmd+S / Ctrl+S)"
            className="h-7 px-2.5 text-xs"
          >
            {isSaving ? (
              <Loader2 className="size-3.5 animate-spin" />
            ) : (
              <Save className="size-3.5" />
            )}
            Save
          </Button>
        </div>
      </div>

      {/* Formatting toolbar (Rich mode) */}
      {viewMode === "rich" && editor && (
        <div
          role="toolbar"
          aria-label="Formatting toolbar"
          className="flex flex-wrap items-center gap-0.5 border-b border-border bg-background/60 px-3 py-1.5"
        >
          <ToolbarButton
            label="Heading 1"
            active={editor.isActive("heading", { level: 1 })}
            onClick={() =>
              editor.chain().focus().toggleHeading({ level: 1 }).run()
            }
          >
            <Heading1 className="size-4" />
          </ToolbarButton>
          <ToolbarButton
            label="Heading 2"
            active={editor.isActive("heading", { level: 2 })}
            onClick={() =>
              editor.chain().focus().toggleHeading({ level: 2 }).run()
            }
          >
            <Heading2 className="size-4" />
          </ToolbarButton>
          <ToolbarButton
            label="Heading 3"
            active={editor.isActive("heading", { level: 3 })}
            onClick={() =>
              editor.chain().focus().toggleHeading({ level: 3 }).run()
            }
          >
            <Heading3 className="size-4" />
          </ToolbarButton>

          <ToolbarDivider />

          <ToolbarButton
            label="Bold"
            active={editor.isActive("bold")}
            onClick={() => editor.chain().focus().toggleBold().run()}
          >
            <Bold className="size-4" />
          </ToolbarButton>
          <ToolbarButton
            label="Italic"
            active={editor.isActive("italic")}
            onClick={() => editor.chain().focus().toggleItalic().run()}
          >
            <Italic className="size-4" />
          </ToolbarButton>
          <ToolbarButton
            label="Strikethrough"
            active={editor.isActive("strike")}
            onClick={() => editor.chain().focus().toggleStrike().run()}
          >
            <Strikethrough className="size-4" />
          </ToolbarButton>
          <ToolbarButton
            label="Inline code"
            active={editor.isActive("code")}
            onClick={() => editor.chain().focus().toggleCode().run()}
          >
            <Code className="size-4" />
          </ToolbarButton>

          <ToolbarDivider />

          <ToolbarButton
            label="Bullet list"
            active={editor.isActive("bulletList")}
            onClick={() => editor.chain().focus().toggleBulletList().run()}
          >
            <List className="size-4" />
          </ToolbarButton>
          <ToolbarButton
            label="Ordered list"
            active={editor.isActive("orderedList")}
            onClick={() => editor.chain().focus().toggleOrderedList().run()}
          >
            <ListOrdered className="size-4" />
          </ToolbarButton>
          <ToolbarButton
            label="Task checklist"
            active={editor.isActive("taskList")}
            onClick={() => editor.chain().focus().toggleTaskList().run()}
          >
            <ListChecks className="size-4" />
          </ToolbarButton>

          <ToolbarDivider />

          <ToolbarButton
            label="Code block"
            active={editor.isActive("codeBlock")}
            onClick={() => editor.chain().focus().toggleCodeBlock().run()}
          >
            <Code2 className="size-4" />
          </ToolbarButton>
          <ToolbarButton
            label="Blockquote"
            active={editor.isActive("blockquote")}
            onClick={() => editor.chain().focus().toggleBlockquote().run()}
          >
            <Quote className="size-4" />
          </ToolbarButton>
        </div>
      )}

      {saveError && (
        <div
          role="alert"
          className="border-b border-[var(--status-crimson-border)] bg-[var(--status-crimson-bg)] px-4 py-2 text-xs text-[var(--status-crimson-fg)]"
        >
          {saveError}
        </div>
      )}

      {/* Editor surface */}
      {viewMode === "rich" ? (
        <div className={cn("bg-background/40", fontClass, sizeClass)}>
          <EditorContent editor={editor} />
        </div>
      ) : (
        <textarea
          aria-label="Raw Markdown editor"
          value={value}
          onChange={(e) => {
            lastEmittedRef.current = e.target.value;
            onChange(e.target.value);
          }}
          placeholder="# Specification&#10;&#10;Write canonical Markdown here..."
          spellCheck={false}
          className={cn(
            "min-h-[380px] w-full resize-y bg-background/40 px-6 py-5 font-mono text-foreground outline-none",
            textSize === "sm"
              ? "text-xs leading-relaxed"
              : textSize === "lg"
                ? "text-base leading-relaxed"
                : "text-sm leading-relaxed"
          )}
        />
      )}
    </div>
  );
}

function ToolbarButton({
  label,
  active,
  onClick,
  children,
}: {
  label: string;
  active: boolean;
  onClick: () => void;
  children: React.ReactNode;
}) {
  return (
    <button
      type="button"
      onClick={onClick}
      aria-label={label}
      aria-pressed={active}
      title={label}
      className={cn(
        "inline-flex size-7 items-center justify-center rounded-sm transition-colors cursor-pointer outline-none focus-visible:ring-2 focus-visible:ring-ring/40",
        active
          ? "bg-accent text-accent-foreground"
          : "text-muted-foreground hover:bg-muted hover:text-foreground"
      )}
    >
      {children}
    </button>
  );
}

function ToolbarDivider() {
  return <span className="mx-1 h-4 w-px bg-border" aria-hidden="true" />;
}
