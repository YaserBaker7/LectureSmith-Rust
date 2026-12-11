import React, { useEffect, useMemo, useState } from "react";
import ReactMarkdown from "react-markdown";
import remarkGfm from "remark-gfm";
import remarkMath from "remark-math";
import rehypeKatex from "rehype-katex";
import {
  Check,
  Copy,
  Lightbulb,
  AlertTriangle,
  Info,
  Bookmark,
  Maximize2,
  X,
  ChevronLeft,
  ChevronRight,
} from "lucide-react";
import { api, resolveImageSrc } from "../api";

interface MarkdownRendererProps {
  markdown: string;
  slideImagePaths?: string[];
  compact?: boolean;
}

/** Normalizes Obsidian ![[slides/slide_01.png]] and ensures standalone $$...$$ blocks render as KaTeX display math. */
function normalizeMarkdownInput(md: string): string {
  let out = md.replace(/!\[\[([^\]]+)\]\]/g, (_m, inner: string) => {
    const clean = inner.trim();
    const numMatch = clean.match(/(\d+)/);
    const label = numMatch ? `Slide ${parseInt(numMatch[1], 10)}` : "Slide";
    return `![${label}](${clean})`;
  });

  // Promote single-line display equations `$$expr$$` on their own line into multiline `$$\nexpr\n$$`
  // while preserving leading indentation so nested list items are never broken into indented code blocks.
  out = out.replace(/^([ \t]*)\$\$([^\n$]+?)\$\$[ \t]*$/gm, (_m, indent: string, expr: string) => {
    return `${indent}$$\n${indent}${expr.trim()}\n${indent}$$`;
  });

  return out;
}

function buildSlideLookup(paths: string[]): Map<string, string> {
  const map = new Map<string, string>();
  paths.forEach((p, idx) => {
    const normalized = p.replace(/\\/g, "/");
    const fileName = normalized.split("/").pop()?.toLowerCase();
    if (fileName && !p.startsWith("data:")) {
      map.set(fileName, p);
      const numMatch = fileName.match(/(\d+)/);
      if (numMatch) {
        map.set(`num:${parseInt(numMatch[1], 10)}`, p);
      }
    }
    map.set(`num:${idx + 1}`, p);
  });
  return map;
}

function CodeBlock({ className, children }: { className?: string; children?: React.ReactNode }) {
  const [copied, setCopied] = useState(false);
  const lang = className?.replace("language-", "") || "";
  const codeText = String(children ?? "").replace(/\n$/, "");

  const handleCopy = async () => {
    await api.copyToClipboard(codeText);
    setCopied(true);
    setTimeout(() => setCopied(false), 1600);
  };

  return (
    <div
      className="my-4 rounded-xl border overflow-hidden"
      style={{
        backgroundColor: "var(--bg-code)",
        borderColor: "var(--border-hairline)",
      }}
    >
      <div
        className="flex items-center justify-between px-3.5 py-2 border-b text-[11px]"
        style={{
          backgroundColor: "var(--bg-subtle)",
          borderColor: "var(--border-subtle)",
          color: "var(--text-muted)",
        }}
      >
        <span className="font-mono-code lowercase tracking-tight">{lang || "code"}</span>
        <button
          onClick={handleCopy}
          className="flex items-center gap-1.5 px-2 py-0.5 rounded-md transition-colors cursor-pointer"
          style={{
            color: copied ? "var(--accent-success)" : "var(--text-secondary)",
            backgroundColor: copied ? "var(--accent-success-bg)" : "transparent",
          }}
        >
          {copied ? <Check className="w-3 h-3" /> : <Copy className="w-3 h-3" />}
          <span>{copied ? "Copied" : "Copy"}</span>
        </button>
      </div>
      <pre className="p-4 overflow-x-auto m-0 text-[12.5px] leading-[1.65] font-mono-code">
        <code style={{ color: "var(--text-primary)" }}>{codeText}</code>
      </pre>
    </div>
  );
}

function CalloutOrQuote({ children }: { children?: React.ReactNode }) {
  const topChildren = React.Children.toArray(children);
  const firstElIdx = topChildren.findIndex((c) => React.isValidElement(c));
  const firstEl = firstElIdx >= 0 ? topChildren[firstElIdx] : null;

  if (!firstEl || !React.isValidElement<{ children?: React.ReactNode }>(firstEl)) {
    return (
      <blockquote
        className="my-4 pl-4 py-1 border-l-2 italic"
        style={{
          borderColor: "var(--border-strong)",
          color: "var(--text-secondary)",
        }}
      >
        {children}
      </blockquote>
    );
  }

  const innerNodes = React.Children.toArray(firstEl.props.children);
  const firstText = innerNodes[0];
  const prefixMatch =
    typeof firstText === "string"
      ? firstText.match(/^\s*\[!(tip|important|warning|note|caution)\][ \t]*/i)
      : null;

  if (!prefixMatch) {
    return (
      <blockquote
        className="my-4 pl-4 py-1 border-l-2 italic"
        style={{
          borderColor: "var(--border-strong)",
          color: "var(--text-secondary)",
        }}
      >
        {children}
      </blockquote>
    );
  }

  const kind = prefixMatch[1].toLowerCase();
  const meta =
    kind === "tip"
      ? { defaultLabel: "Tip", icon: Lightbulb, color: "var(--accent-success)", bg: "var(--accent-success-bg)" }
      : kind === "important"
        ? { defaultLabel: "Important", icon: Bookmark, color: "var(--accent-info)", bg: "var(--accent-info-bg)" }
        : kind === "warning" || kind === "caution"
          ? { defaultLabel: "Warning", icon: AlertTriangle, color: "var(--accent-warn)", bg: "var(--accent-warn-bg)" }
          : { defaultLabel: "Note", icon: Info, color: "var(--text-secondary)", bg: "var(--bg-subtle)" };

  const Icon = meta.icon;

  // Split the first paragraph's React nodes at the first newline / <br> so KaTeX math in the title
  // renders natively in the callout header and never leaks into the body.
  const titleNodes: React.ReactNode[] = [];
  const remainingFirstParaNodes: React.ReactNode[] = [];
  let passedNewline = false;

  innerNodes.forEach((node, idx) => {
    const current = idx === 0 && typeof node === "string" ? node.slice(prefixMatch[0].length) : node;

    if (passedNewline) {
      remainingFirstParaNodes.push(current);
      return;
    }

    if (typeof current === "string") {
      const nlIdx = current.indexOf("\n");
      if (nlIdx >= 0) {
        const before = current.slice(0, nlIdx);
        const after = current.slice(nlIdx + 1);
        if (before) titleNodes.push(before);
        if (after) remainingFirstParaNodes.push(after);
        passedNewline = true;
      } else if (current) {
        titleNodes.push(current);
      }
    } else if (React.isValidElement(current) && current.type === "br") {
      passedNewline = true;
    } else {
      titleNodes.push(current);
    }
  });

  const hasTitleContent = titleNodes.some((n) => (typeof n === "string" ? n.trim().length > 0 : true));
  const hasRemainingFirstPara = remainingFirstParaNodes.some((n) =>
    typeof n === "string" ? n.trim().length > 0 : true
  );

  const cleanedBody = topChildren
    .map((child, idx) => {
      if (idx === firstElIdx) {
        return hasRemainingFirstPara
          ? React.cloneElement(firstEl, {}, ...remainingFirstParaNodes)
          : null;
      }
      return child;
    })
    .filter(Boolean);

  return (
    <div
      className="my-4 rounded-xl px-4 py-3.5 border"
      style={{
        backgroundColor: meta.bg,
        borderColor: "var(--border-subtle)",
      }}
    >
      <div className="flex items-center gap-2 mb-1.5 text-[12.5px] font-semibold tracking-tight flex-wrap" style={{ color: meta.color }}>
        <Icon className="w-3.5 h-3.5 shrink-0" strokeWidth={2} />
        <span>{hasTitleContent ? titleNodes : meta.defaultLabel}</span>
      </div>
      {cleanedBody.length > 0 && (
        <div className="text-[13.5px] leading-[1.68] [&>p]:my-1" style={{ color: "var(--text-primary)" }}>
          {cleanedBody}
        </div>
      )}
    </div>
  );
}

/** Renders `## Slide X — Title` with a crisp Apple/Linear-style monospace eyebrow badge while preserving KaTeX math & inline formatting in the title. */
function SlideAwareHeading({ children }: { children?: React.ReactNode }) {
  const childArray = React.Children.toArray(children);
  const first = childArray[0];

  if (typeof first !== "string") {
    return <h2>{children}</h2>;
  }

  const prefixMatch = first.match(/^\s*(?:Slide|Slides|Dias)\s+(\d+)\s*[—–\-:]\s*/i);
  if (!prefixMatch) {
    return <h2>{children}</h2>;
  }

  const num = parseInt(prefixMatch[1], 10);
  const remainderFirst = first.slice(prefixMatch[0].length);
  const titleNodes = [
    ...(remainderFirst ? [remainderFirst] : []),
    ...childArray.slice(1),
  ];

  if (titleNodes.length === 0) {
    return <h2>{children}</h2>;
  }

  return (
    <div
      id={`ls-slide-${num}`}
      className={num === 1 ? "mt-6 mb-3.5" : "mt-9 mb-3.5 pt-6 border-t"}
      style={num === 1 ? undefined : { borderColor: "var(--border-subtle)" }}
    >
      <div className="flex items-center gap-2.5 flex-wrap">
        <span
          className="inline-flex items-center h-5 px-2 rounded-md border text-[10.5px] font-semibold font-mono-code tracking-wider uppercase tabular-nums shrink-0"
          style={{
            backgroundColor: "var(--bg-subtle)",
            borderColor: "var(--border-hairline)",
            color: "var(--text-muted)",
          }}
        >
          Slide {String(num).padStart(2, "0")}
        </span>
        <h2 className="!m-0 !p-0 !border-0 text-[1.18rem] font-semibold tracking-[-0.018em]">
          {titleNodes}
        </h2>
      </div>
    </div>
  );
}

export function MarkdownRenderer({
  markdown,
  slideImagePaths = [],
  compact = false,
}: MarkdownRendererProps) {
  const [lightboxIdx, setLightboxIdx] = useState<number | null>(null);

  const normalized = useMemo(() => normalizeMarkdownInput(markdown), [markdown]);
  const slideLookup = useMemo(() => buildSlideLookup(slideImagePaths), [slideImagePaths]);

  const resolvedSlides = useMemo(
    () => slideImagePaths.map((p) => resolveImageSrc(p)),
    [slideImagePaths]
  );

  // Keyboard navigation inside slide lightbox (Esc / Left / Right)
  useEffect(() => {
    if (lightboxIdx === null) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") setLightboxIdx(null);
      else if (e.key === "ArrowLeft" && lightboxIdx > 0) setLightboxIdx(lightboxIdx - 1);
      else if (e.key === "ArrowRight" && lightboxIdx < resolvedSlides.length - 1) {
        setLightboxIdx(lightboxIdx + 1);
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [lightboxIdx, resolvedSlides.length]);

  return (
    <>
      <div className={`ls-prose ${compact ? "ls-prose-compact" : ""}`}>
        <ReactMarkdown
          remarkPlugins={[remarkGfm, remarkMath]}
          rehypePlugins={[rehypeKatex]}
          components={{
            h2({ children }) {
              if (compact) return <h2>{children}</h2>;
              return <SlideAwareHeading>{children}</SlideAwareHeading>;
            },
            p({ node, children }) {
              const firstChild = node?.children?.[0];
              if (
                node?.children?.length === 1 &&
                firstChild &&
                "tagName" in firstChild &&
                firstChild.tagName === "img"
              ) {
                return <>{children}</>;
              }
              return <p>{children}</p>;
            },
            pre({ children }) {
              return <>{children}</>;
            },
            code({ className, children, ...props }) {
              const isBlock = Boolean(className) || String(children).includes("\n");
              if (isBlock) {
                return <CodeBlock className={className}>{children}</CodeBlock>;
              }
              return <code {...props}>{children}</code>;
            },
            blockquote({ children }) {
              return <CalloutOrQuote>{children}</CalloutOrQuote>;
            },
            img({ src, alt }) {
              const rawSrc = (src || "").trim();
              const fileName = rawSrc.replace(/\\/g, "/").split("/").pop()?.toLowerCase() || "";
              const numMatch = fileName.match(/(\d+)/);
              const slideNum = numMatch ? parseInt(numMatch[1], 10) : null;

              const mapped =
                slideLookup.get(fileName) ||
                (slideNum ? slideLookup.get(`num:${slideNum}`) : undefined) ||
                rawSrc;

              const finalSrc = resolveImageSrc(mapped);
              const idxInList = slideNum ? slideNum - 1 : -1;

              if (
                !finalSrc ||
                (!finalSrc.startsWith("data:") &&
                  !finalSrc.startsWith("http") &&
                  !finalSrc.startsWith("asset:") &&
                  !finalSrc.startsWith("https://asset"))
              ) {
                return (
                  <div
                    className="my-3.5 px-3.5 py-2.5 rounded-xl border text-[12px] flex items-center gap-2"
                    style={{
                      backgroundColor: "var(--bg-subtle)",
                      borderColor: "var(--border-hairline)",
                      color: "var(--text-muted)",
                    }}
                  >
                    <span>{alt || fileName || "Slide image"}</span>
                  </div>
                );
              }

              return (
                <figure className="my-4 group">
                  <div
                    onClick={() => {
                      if (idxInList >= 0 && idxInList < resolvedSlides.length) {
                        setLightboxIdx(idxInList);
                      }
                    }}
                    className="relative rounded-xl overflow-hidden border transition-all cursor-zoom-in"
                    style={{
                      borderColor: "var(--border-hairline)",
                      backgroundColor: "var(--bg-subtle)",
                      boxShadow: "var(--shadow-card)",
                    }}
                  >
                    <img
                      src={finalSrc}
                      alt={alt || "Lecture slide"}
                      loading="lazy"
                      className="w-full max-h-[380px] object-contain block mx-auto transition-transform duration-200 group-hover:scale-[1.005]"
                    />
                    {idxInList >= 0 && idxInList < resolvedSlides.length && (
                      <div
                        className="absolute bottom-2.5 right-2.5 h-7 px-2.5 rounded-lg flex items-center gap-1.5 text-[11px] font-medium opacity-0 group-hover:opacity-100 transition-opacity backdrop-blur-md"
                        style={{
                          backgroundColor: "rgba(12, 12, 16, 0.72)",
                          color: "#f4f4f6",
                          border: "1px solid rgba(255,255,255,0.12)",
                        }}
                      >
                        <Maximize2 className="w-3 h-3" />
                        <span>Expand</span>
                      </div>
                    )}
                  </div>
                </figure>
              );
            },
          }}
        >
          {normalized}
        </ReactMarkdown>
      </div>

      {/* Crisp Slide Lightbox Modal */}
      {lightboxIdx !== null && resolvedSlides[lightboxIdx] && (
        <div
          className="fixed inset-0 z-50 flex items-center justify-center p-8 backdrop-blur-md"
          style={{ backgroundColor: "rgba(0, 0, 0, 0.8)" }}
          onClick={() => setLightboxIdx(null)}
        >
          <div
            className="relative max-w-5xl w-full flex flex-col items-center gap-3"
            onClick={(e) => e.stopPropagation()}
          >
            <div className="w-full flex items-center justify-between text-white/80 text-[12.5px] px-1">
              <div className="flex items-center gap-2.5">
                <span className="font-medium tabular-nums">
                  Slide {lightboxIdx + 1} of {resolvedSlides.length}
                </span>
                <span className="text-[11px] text-white/45">← → to navigate · Esc to close</span>
              </div>
              <button
                onClick={() => setLightboxIdx(null)}
                className="w-8 h-8 rounded-lg flex items-center justify-center bg-white/10 hover:bg-white/20 text-white transition-colors cursor-pointer"
              >
                <X className="w-4 h-4" />
              </button>
            </div>

            <div className="relative w-full flex items-center justify-center">
              {lightboxIdx > 0 && (
                <button
                  onClick={() => setLightboxIdx(lightboxIdx - 1)}
                  className="absolute left-3 w-10 h-10 rounded-full flex items-center justify-center bg-black/60 hover:bg-black/80 text-white border border-white/15 transition-colors cursor-pointer"
                >
                  <ChevronLeft className="w-5 h-5" />
                </button>
              )}

              <img
                src={resolvedSlides[lightboxIdx]}
                alt={`Slide ${lightboxIdx + 1}`}
                className="max-h-[78vh] max-w-full rounded-xl border border-white/15 shadow-2xl object-contain"
              />

              {lightboxIdx < resolvedSlides.length - 1 && (
                <button
                  onClick={() => setLightboxIdx(lightboxIdx + 1)}
                  className="absolute right-3 w-10 h-10 rounded-full flex items-center justify-center bg-black/60 hover:bg-black/80 text-white border border-white/15 transition-colors cursor-pointer"
                >
                  <ChevronRight className="w-5 h-5" />
                </button>
              )}
            </div>
          </div>
        </div>
      )}
    </>
  );
}
