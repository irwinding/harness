import * as React from "react";

interface Segment {
  type: "text" | "codeblock";
  content: string;
  language?: string;
}

function parseCodeBlocks(raw: string): Segment[] {
  const segments: Segment[] = [];
  const fenceRegex = /```([a-zA-Z0-9_-]*)\n?([\s\S]*?)```/g;
  let lastIndex = 0;
  let match: RegExpExecArray | null;

  while ((match = fenceRegex.exec(raw)) !== null) {
    if (match.index > lastIndex) {
      segments.push({
        type: "text",
        content: raw.slice(lastIndex, match.index),
      });
    }
    segments.push({
      type: "codeblock",
      language: match[1] || undefined,
      content: match[2].replace(/\n$/, ""),
    });
    lastIndex = match.index + match[0].length;
  }

  if (lastIndex < raw.length) {
    segments.push({
      type: "text",
      content: raw.slice(lastIndex),
    });
  }

  return segments;
}

function renderInlineCode(text: string): React.ReactNode {
  const parts = text.split(/(`[^`\n]+`)/g);
  if (parts.length === 1) {
    return text;
  }
  return parts.map((part, idx) => {
    if (part.startsWith("`") && part.endsWith("`") && part.length > 2) {
      return (
        <code
          key={idx}
          className="rounded bg-muted px-1.5 py-0.5 font-mono text-[0.85em] text-foreground"
        >
          {part.slice(1, -1)}
        </code>
      );
    }
    return <React.Fragment key={idx}>{part}</React.Fragment>;
  });
}

export interface MessageContentProps {
  text: string;
  isStreaming?: boolean;
}

export function MessageContent({ text, isStreaming }: MessageContentProps) {
  const segments = React.useMemo(() => parseCodeBlocks(text), [text]);

  return (
    <div className="space-y-3 text-sm leading-relaxed text-foreground">
      {segments.map((segment, index) => {
        if (segment.type === "codeblock") {
          return (
            <div
              key={index}
              className="overflow-hidden rounded-md border border-border bg-muted/60"
            >
              {segment.language && (
                <div className="border-b border-border bg-muted/80 px-3 py-1 font-mono text-[11px] text-muted-foreground">
                  {segment.language}
                </div>
              )}
              <pre className="overflow-x-auto p-3 font-mono text-xs leading-relaxed text-foreground">
                <code>{segment.content}</code>
              </pre>
            </div>
          );
        }

        const isLast = index === segments.length - 1;
        return (
          <div
            key={index}
            className="whitespace-pre-wrap break-words"
          >
            {renderInlineCode(segment.content)}
            {isStreaming && isLast && (
              <span
                className="ml-0.5 inline-block h-3.5 w-1.5 translate-y-0.5 animate-pulse rounded-[1px] bg-primary"
                aria-hidden="true"
              />
            )}
          </div>
        );
      })}
      {segments.length === 0 && isStreaming && (
        <span
          className="inline-block h-3.5 w-1.5 animate-pulse rounded-[1px] bg-primary"
          aria-hidden="true"
        />
      )}
    </div>
  );
}
