import * as React from "react";
import { Check, FileCode2 } from "lucide-react";
import ReactMarkdown, { type Components } from "react-markdown";
import remarkGfm from "remark-gfm";

function isExternalHref(href?: string): boolean {
  if (!href) return false;
  return /^https?:\/\//i.test(href) || /^mailto:/i.test(href);
}

function parseLocalFileHref(href: string): { path: string; line?: number } {
  const withoutScheme = href.replace(/^file:\/\//i, "");
  const hashLineMatch = /^(.*)#L(\d+)(?:-L?\d+)?$/i.exec(withoutScheme);
  if (hashLineMatch) {
    const line = Number.parseInt(hashLineMatch[2], 10);
    return {
      path: hashLineMatch[1],
      line: Number.isFinite(line) && line > 0 ? line : undefined,
    };
  }
  const colonLineMatch = /^(.*):(\d+)(?::\d+)?$/.exec(withoutScheme);
  if (colonLineMatch) {
    const line = Number.parseInt(colonLineMatch[2], 10);
    return {
      path: colonLineMatch[1],
      line: Number.isFinite(line) && line > 0 ? line : undefined,
    };
  }
  return { path: withoutScheme };
}

function LocalFileChip({
  href,
  onOpenFile,
  children,
}: {
  href: string;
  onOpenFile?: (path: string, line?: number) => void;
  children: React.ReactNode;
}) {
  const [copied, setCopied] = React.useState(false);

  React.useEffect(() => {
    if (!copied) return;
    const timer = window.setTimeout(() => setCopied(false), 1500);
    return () => window.clearTimeout(timer);
  }, [copied]);

  function handleClick() {
    if (!href) return;
    if (onOpenFile) {
      const parsed = parseLocalFileHref(href);
      onOpenFile(parsed.path, parsed.line);
      return;
    }
    void navigator.clipboard?.writeText(href).then(() => {
      setCopied(true);
    });
  }

  return (
    <button
      type="button"
      onClick={handleClick}
      title={copied ? `Copied: ${href}` : href}
      data-slot="local-file-chip"
      className="inline-flex max-w-full items-center gap-1 rounded bg-muted px-1.5 py-0.5 font-mono text-[0.85em] text-foreground transition-colors hover:bg-muted/80 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring cursor-pointer align-baseline"
    >
      {copied ? (
        <Check className="size-3 shrink-0 text-[var(--status-sage-fg)]" />
      ) : (
        <FileCode2 className="size-3 shrink-0 text-muted-foreground" />
      )}
      <span className="min-w-0 break-all">{children}</span>
    </button>
  );
}

function createMarkdownComponents(
  onOpenFile?: (path: string, line?: number) => void
): Components {
  return {
    h1: ({ children }) => (
      <h1 className="mt-5 mb-2.5 text-lg font-semibold tracking-tight text-foreground first:mt-0">
        {children}
      </h1>
    ),
    h2: ({ children }) => (
      <h2 className="mt-4 mb-2 text-base font-semibold tracking-tight text-foreground first:mt-0">
        {children}
      </h2>
    ),
    h3: ({ children }) => (
      <h3 className="mt-3.5 mb-1.5 text-sm font-semibold text-foreground first:mt-0">
        {children}
      </h3>
    ),
    h4: ({ children }) => (
      <h4 className="mt-3 mb-1 text-sm font-medium text-foreground first:mt-0">
        {children}
      </h4>
    ),
    p: ({ children }) => (
      <p className="mb-3 leading-relaxed text-foreground last:mb-0">
        {children}
      </p>
    ),
    strong: ({ children }) => (
      <strong className="font-semibold text-foreground">{children}</strong>
    ),
    em: ({ children }) => <em className="italic">{children}</em>,
    ul: ({ children }) => (
      <ul className="mb-3 list-disc space-y-1 pl-5 text-foreground last:mb-0">
        {children}
      </ul>
    ),
    ol: ({ children }) => (
      <ol className="mb-3 list-decimal space-y-1 pl-5 text-foreground last:mb-0">
        {children}
      </ol>
    ),
    li: ({ children }) => (
      <li className="leading-relaxed [&>p]:mb-1 [&>p:last-child]:mb-0">
        {children}
      </li>
    ),
    blockquote: ({ children }) => (
      <blockquote className="my-3 border-l-2 border-primary/60 pl-3.5 text-muted-foreground italic first:mt-0 last:mb-0">
        {children}
      </blockquote>
    ),
    hr: () => <hr className="my-4 border-0 border-t border-border" />,
    table: ({ children }) => (
      <div className="my-3 overflow-x-auto rounded-md border border-border first:mt-0 last:mb-0">
        <table className="w-full border-collapse text-left text-xs">
          {children}
        </table>
      </div>
    ),
    thead: ({ children }) => (
      <thead className="border-b border-border bg-muted/60">{children}</thead>
    ),
    tbody: ({ children }) => (
      <tbody className="divide-y divide-border">{children}</tbody>
    ),
    tr: ({ children }) => <tr>{children}</tr>,
    th: ({ children }) => (
      <th className="px-3 py-2 font-semibold text-foreground">{children}</th>
    ),
    td: ({ children }) => (
      <td className="px-3 py-2 align-top text-foreground">{children}</td>
    ),
    pre: ({ children }) => {
      let language: string | undefined;
      let codeNode: React.ReactNode = children;

      if (React.isValidElement(children)) {
        const childProps = children.props as {
          className?: string;
          children?: React.ReactNode;
        };
        const match = /language-([a-zA-Z0-9_-]+)/.exec(
          childProps.className ?? ""
        );
        if (match) {
          language = match[1];
        }
        codeNode = childProps.children;
      }

      return (
        <div className="my-3 overflow-hidden rounded-md border border-border bg-muted/60 first:mt-0 last:mb-0">
          {language && (
            <div className="border-b border-border bg-muted/80 px-3 py-1 font-mono text-[11px] text-muted-foreground">
              {language}
            </div>
          )}
          <pre className="overflow-x-auto p-3 font-mono text-xs leading-relaxed text-foreground">
            <code>{codeNode}</code>
          </pre>
        </div>
      );
    },
    code: ({ children }) => (
      <code className="rounded bg-muted px-1.5 py-0.5 font-mono text-[0.85em] text-foreground break-words [overflow-wrap:anywhere]">
        {children}
      </code>
    ),
    a: ({ href, children }) => {
      if (isExternalHref(href)) {
        return (
          <a
            href={href}
            target="_blank"
            rel="noopener noreferrer"
            className="text-primary underline underline-offset-2 hover:opacity-80 [overflow-wrap:anywhere]"
          >
            {children}
          </a>
        );
      }
      return (
        <LocalFileChip href={href ?? ""} onOpenFile={onOpenFile}>
          {children}
        </LocalFileChip>
      );
    },
  };
}

export interface MessageContentProps {
  text: string;
  isStreaming?: boolean;
  onOpenFile?: (path: string, line?: number) => void;
}

export function MessageContent({
  text,
  isStreaming,
  onOpenFile,
}: MessageContentProps) {
  const components = React.useMemo(
    () => createMarkdownComponents(onOpenFile),
    [onOpenFile]
  );

  return (
    <div className="min-w-0 max-w-full text-sm leading-relaxed text-foreground break-words [overflow-wrap:anywhere]">
      {text.length > 0 && (
        <ReactMarkdown remarkPlugins={[remarkGfm]} components={components}>
          {text}
        </ReactMarkdown>
      )}
      {isStreaming && (
        <span
          className="mt-1 inline-block h-3.5 w-1.5 animate-pulse rounded-[1px] bg-primary"
          aria-hidden="true"
        />
      )}
    </div>
  );
}
