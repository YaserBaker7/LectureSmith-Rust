import { useEffect, useMemo, useState } from "react";
import {
  Search,
  Trash2,
  ExternalLink,
  Folder,
  ArrowUpRight,
  Copy,
  Check,
  FileText,
  MessageSquare,
  Clock,
} from "lucide-react";
import type { ChatMessageDto, HistorySessionDto } from "../types";
import { MarkdownRenderer } from "./MarkdownRenderer";
import { ChatPanel } from "./ChatPanel";
import { api } from "../api";

interface HistoryViewProps {
  sessions: HistorySessionDto[];
  isApiKeyValid: boolean;
  hasActiveModel: boolean;
  onDeleteSession: (sessionId: string) => void;
  onResumeInStudio: (session: HistorySessionDto) => void;
  onSendHistoryChat: (session: HistorySessionDto, text: string) => void;
  streamingSessionId: string | null;
  streamingMessages: Record<string, ChatMessageDto[]>;
}

function formatDate(iso: string): string {
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return "";
  return d.toLocaleDateString(undefined, {
    month: "short",
    day: "numeric",
    year: "numeric",
    hour: "numeric",
    minute: "2-digit",
  });
}

export function HistoryView({
  sessions,
  isApiKeyValid,
  hasActiveModel,
  onDeleteSession,
  onResumeInStudio,
  onSendHistoryChat,
  streamingSessionId,
  streamingMessages,
}: HistoryViewProps) {
  const [query, setQuery] = useState("");
  const [selectedCourseFilter, setSelectedCourseFilter] = useState<string>("All");
  const [selectedId, setSelectedId] = useState<string | null>(sessions[0]?.id ?? null);
  const [subTab, setSubTab] = useState<"notes" | "chat">("notes");
  const [previewMode, setPreviewMode] = useState<"rendered" | "raw">("rendered");
  const [slideImages, setSlideImages] = useState<string[]>([]);
  const [copied, setCopied] = useState(false);

  const uniqueCourses = useMemo(() => {
    const set = new Set<string>();
    sessions.forEach((s) => {
      if (s.courseName.trim()) set.add(s.courseName.trim());
    });
    return ["All", ...Array.from(set)];
  }, [sessions]);

  const filtered = useMemo(() => {
    const q = query.trim().toLowerCase();
    return sessions.filter((s) => {
      const courseMatch =
        selectedCourseFilter === "All" ||
        (s.courseName || "General") === selectedCourseFilter;
      if (!courseMatch) return false;
      if (!q) return true;
      return (
        s.lectureTitle.toLowerCase().includes(q) ||
        s.courseName.toLowerCase().includes(q) ||
        s.slidesFileName.toLowerCase().includes(q)
      );
    });
  }, [sessions, query, selectedCourseFilter]);

  const selected = useMemo(
    () => filtered.find((s) => s.id === selectedId) ?? filtered[0] ?? null,
    [filtered, selectedId]
  );

  useEffect(() => {
    if (!selected) {
      setSlideImages([]);
      return;
    }
    let cancelled = false;
    api.resolveSlideImagesForOutput(selected.outputFilePath).then((paths) => {
      if (!cancelled) setSlideImages(paths);
    });
    return () => {
      cancelled = true;
    };
  }, [selected?.id, selected?.outputFilePath]);

  const activeChatMessages: ChatMessageDto[] = useMemo(() => {
    if (!selected) return [];
    const live = streamingMessages[selected.id];
    const base = live ?? selected.chatHistory;
    if (base.length === 0) {
      return [
        {
          content: `I've reviewed your lecture notes for **${selected.lectureTitle || selected.slidesFileName}**. Ask me anything about this material.`,
          isUser: false,
          timestamp: selected.timestamp,
        },
      ];
    }
    return base;
  }, [selected, streamingMessages]);

  const handleCopy = async () => {
    if (!selected) return;
    await api.copyToClipboard(selected.markdownContent);
    setCopied(true);
    setTimeout(() => setCopied(false), 1600);
  };

  return (
    <div className="flex-1 min-w-0 h-full flex overflow-hidden">
      {/* Left Master List */}
      <aside
        className="w-[320px] shrink-0 h-full flex flex-col border-r"
        style={{
          backgroundColor: "var(--bg-inspector)",
          borderColor: "var(--border-hairline)",
        }}
      >
        <div
          className="p-3.5 border-b space-y-2.5"
          style={{ borderColor: "var(--border-subtle)" }}
        >
          <div className="flex items-center justify-between">
            <h2 className="text-[13.5px] font-semibold" style={{ color: "var(--text-primary)" }}>
              Saved Lectures
            </h2>
            <span className="text-[11.5px] tabular-nums" style={{ color: "var(--text-muted)" }}>
              {filtered.length}
            </span>
          </div>

          <div
            className="h-8 px-2.5 rounded-lg border flex items-center gap-2"
            style={{
              backgroundColor: "var(--bg-subtle)",
              borderColor: "var(--border-subtle)",
            }}
          >
            <Search className="w-3.5 h-3.5 shrink-0" style={{ color: "var(--text-muted)" }} />
            <input
              type="text"
              value={query}
              onChange={(e) => setQuery(e.target.value)}
              placeholder="Search lectures or courses..."
              className="flex-1 bg-transparent outline-none text-[12.5px]"
              style={{ color: "var(--text-primary)" }}
            />
          </div>

          {uniqueCourses.length > 2 && (
            <div className="flex flex-wrap items-center gap-1.5 pt-0.5">
              {uniqueCourses.map((course) => {
                const active = selectedCourseFilter === course;
                return (
                  <button
                    key={course}
                    onClick={() => setSelectedCourseFilter(course)}
                    className="px-2 py-0.5 rounded-md text-[11px] max-w-full truncate transition-all cursor-pointer active:scale-[0.97]"
                    style={{
                      backgroundColor: active ? "var(--cta-bg)" : "var(--bg-subtle)",
                      color: active ? "var(--cta-fg)" : "var(--text-secondary)",
                      fontWeight: active ? 550 : 450,
                    }}
                  >
                    {course}
                  </button>
                );
              })}
            </div>
          )}
        </div>

        <div className="flex-1 overflow-y-auto p-2 space-y-1">
          {filtered.length === 0 ? (
            <div className="h-full flex flex-col items-center justify-center px-6 text-center py-12">
              <Clock className="w-6 h-6 mb-2.5" style={{ color: "var(--text-faint)" }} />
              <div className="text-[13px] font-medium" style={{ color: "var(--text-secondary)" }}>
                No lectures found
              </div>
              <p className="text-[11.5px] mt-1" style={{ color: "var(--text-muted)" }}>
                Generated study notes will be archived here automatically.
              </p>
            </div>
          ) : (
            filtered.map((s) => {
              const isSelected = selected?.id === s.id;
              const title =
                s.lectureTitle || s.slidesFileName.replace(/\.pdf$/i, "") || "Lecture Notes";
              return (
                <div
                  key={s.id}
                  onClick={() => setSelectedId(s.id)}
                  className="group relative rounded-xl px-3 py-2.5 transition-colors cursor-pointer border"
                  style={{
                    backgroundColor: isSelected ? "var(--bg-subtle)" : "transparent",
                    borderColor: isSelected ? "var(--border-hairline)" : "transparent",
                  }}
                >
                  <div className="flex items-center justify-between gap-2">
                    <span
                      className="text-[11px] font-medium truncate"
                      style={{ color: "var(--text-muted)" }}
                    >
                      {s.courseName || "General"}
                    </span>
                    <span
                      className="text-[10px] px-1.5 py-0.2 rounded border shrink-0"
                      style={{
                        borderColor: "var(--border-subtle)",
                        color: "var(--text-muted)",
                      }}
                    >
                      {s.format}
                    </span>
                  </div>

                  <div
                    className="text-[13px] font-medium truncate mt-1 pr-6"
                    style={{ color: "var(--text-primary)" }}
                  >
                    {title}
                  </div>

                  <div
                    className="flex items-center justify-between mt-1.5 text-[11px]"
                    style={{ color: "var(--text-faint)" }}
                  >
                    <span className="truncate">{formatDate(s.timestamp)}</span>
                    {s.chatHistory.length > 0 && (
                      <span className="shrink-0 tabular-nums">{s.chatHistory.length} msg</span>
                    )}
                  </div>

                  <button
                    onClick={(e) => {
                      e.stopPropagation();
                      onDeleteSession(s.id);
                    }}
                    title="Remove from history (exported file stays on disk)"
                    className="opacity-0 group-hover:opacity-100 transition-opacity absolute right-2 bottom-2 w-6 h-6 rounded-md flex items-center justify-center cursor-pointer"
                    style={{ color: "var(--accent-danger)" }}
                  >
                    <Trash2 className="w-3.5 h-3.5" />
                  </button>
                </div>
              );
            })
          )}
        </div>
      </aside>

      {/* Right Detail Studio */}
      <section
        className="flex-1 min-w-0 h-full flex flex-col"
        style={{ backgroundColor: "var(--bg-canvas)" }}
      >
        {!selected ? (
          <div className="h-full flex flex-col items-center justify-center px-8 text-center">
            <FileText className="w-7 h-7 mb-3" style={{ color: "var(--text-faint)" }} />
            <div className="text-[15px] font-medium" style={{ color: "var(--text-secondary)" }}>
              Select a lecture to inspect
            </div>
            <p className="text-[12.5px] mt-1" style={{ color: "var(--text-muted)" }}>
              Review saved notes, open exported files, or continue follow-up Q&amp;A.
            </p>
          </div>
        ) : (
          <>
            {/* Session Header Banner */}
            <div
              className="shrink-0 px-6 py-4 border-b flex items-center justify-between gap-4"
              style={{ borderColor: "var(--border-subtle)" }}
            >
              <div className="min-w-0">
                <div className="flex items-center gap-2 text-[11.5px]" style={{ color: "var(--text-muted)" }}>
                  <span className="font-medium" style={{ color: "var(--text-secondary)" }}>
                    {selected.courseName || "General"}
                  </span>
                  <span>·</span>
                  <span>{formatDate(selected.timestamp)}</span>
                  <span>·</span>
                  <span>{selected.format}</span>
                </div>
                <h1
                  className="text-[17px] font-semibold tracking-tight truncate mt-0.5"
                  style={{ color: "var(--text-primary)" }}
                >
                  {selected.lectureTitle || selected.slidesFileName || "Lecture Notes"}
                </h1>
                {selected.outputFilePath && (
                  <div className="flex items-center gap-2 mt-0.5 text-[11px]" style={{ color: "var(--text-muted)" }}>
                    <span className="truncate max-w-[480px] font-mono-code">
                      {selected.outputFilePath}
                    </span>
                    {!selected.fileExists && (
                      <span style={{ color: "var(--accent-danger)" }}>(moved or deleted)</span>
                    )}
                  </div>
                )}
              </div>

              <div className="flex items-center gap-1.5 shrink-0">
                <button
                  disabled={!selected.fileExists}
                  onClick={() => api.openFile(selected.outputFilePath)}
                  className="h-8 px-2.5 rounded-lg border text-[12px] font-medium flex items-center gap-1.5 transition-colors cursor-pointer disabled:opacity-35"
                  style={{
                    backgroundColor: "var(--bg-subtle)",
                    borderColor: "var(--border-hairline)",
                    color: "var(--text-primary)",
                  }}
                >
                  <ExternalLink className="w-3.5 h-3.5" />
                  <span>Open</span>
                </button>
                <button
                  onClick={() => api.openFolderSelect(selected.outputFilePath)}
                  className="h-8 px-2.5 rounded-lg border text-[12px] font-medium flex items-center gap-1.5 transition-colors cursor-pointer"
                  style={{
                    backgroundColor: "var(--bg-subtle)",
                    borderColor: "var(--border-hairline)",
                    color: "var(--text-primary)",
                  }}
                >
                  <Folder className="w-3.5 h-3.5" />
                  <span>Folder</span>
                </button>
                <button
                  onClick={() => onResumeInStudio(selected)}
                  className="h-8 px-3 rounded-lg text-[12px] font-medium flex items-center gap-1.5 transition-all cursor-pointer active:scale-[0.98]"
                  style={{
                    backgroundColor: "var(--cta-bg)",
                    color: "var(--cta-fg)",
                  }}
                >
                  <span>Open in Studio</span>
                  <ArrowUpRight className="w-3.5 h-3.5" />
                </button>
              </div>
            </div>

            {/* Sub-Tabs Bar */}
            <div
              className="h-11 shrink-0 px-6 border-b flex items-center justify-between"
              style={{ borderColor: "var(--border-subtle)" }}
            >
              <div className="flex items-center gap-1">
                <button
                  onClick={() => setSubTab("notes")}
                  className="h-7 px-3 rounded-lg text-[12.5px] flex items-center gap-1.5 transition-colors cursor-pointer"
                  style={{
                    backgroundColor: subTab === "notes" ? "var(--bg-hover)" : "transparent",
                    color: subTab === "notes" ? "var(--text-primary)" : "var(--text-secondary)",
                    fontWeight: subTab === "notes" ? 550 : 450,
                  }}
                >
                  <FileText className="w-3.5 h-3.5" />
                  <span>Notes</span>
                </button>
                <button
                  onClick={() => setSubTab("chat")}
                  className="h-7 px-3 rounded-lg text-[12.5px] flex items-center gap-1.5 transition-colors cursor-pointer"
                  style={{
                    backgroundColor: subTab === "chat" ? "var(--bg-hover)" : "transparent",
                    color: subTab === "chat" ? "var(--text-primary)" : "var(--text-secondary)",
                    fontWeight: subTab === "chat" ? 550 : 450,
                  }}
                >
                  <MessageSquare className="w-3.5 h-3.5" />
                  <span>Follow-up Q&amp;A</span>
                  {selected.chatHistory.length > 0 && (
                    <span className="text-[11px] tabular-nums opacity-70">
                      {selected.chatHistory.length}
                    </span>
                  )}
                </button>
              </div>

              {subTab === "notes" && (
                <div className="flex items-center gap-2">
                  <div
                    className="flex items-center p-0.5 rounded-lg border"
                    style={{
                      backgroundColor: "var(--bg-subtle)",
                      borderColor: "var(--border-subtle)",
                    }}
                  >
                    {(["rendered", "raw"] as const).map((m) => (
                      <button
                        key={m}
                        onClick={() => setPreviewMode(m)}
                        className="h-6 px-2 rounded-md text-[11px] cursor-pointer"
                        style={{
                          backgroundColor: previewMode === m ? "var(--bg-elevated)" : "transparent",
                          color: previewMode === m ? "var(--text-primary)" : "var(--text-muted)",
                          fontWeight: previewMode === m ? 550 : 450,
                        }}
                      >
                        {m === "rendered" ? "Rendered" : "Raw .md"}
                      </button>
                    ))}
                  </div>
                  <button
                    onClick={handleCopy}
                    className="h-7 px-2.5 rounded-lg border text-[11.5px] font-medium flex items-center gap-1.5 cursor-pointer"
                    style={{
                      backgroundColor: "var(--bg-subtle)",
                      borderColor: "var(--border-subtle)",
                      color: copied ? "var(--accent-success)" : "var(--text-secondary)",
                    }}
                  >
                    {copied ? <Check className="w-3 h-3" /> : <Copy className="w-3 h-3" />}
                    <span>{copied ? "Copied" : "Copy"}</span>
                  </button>
                </div>
              )}
            </div>

            {/* Body */}
            <div className="flex-1 min-h-0 overflow-hidden">
              {subTab === "notes" ? (
                <div className="h-full overflow-y-auto">
                  {previewMode === "rendered" ? (
                    <div className="max-w-[740px] mx-auto px-8 py-8">
                      <MarkdownRenderer
                        markdown={selected.markdownContent}
                        slideImagePaths={slideImages}
                      />
                    </div>
                  ) : (
                    <div className="max-w-[780px] mx-auto px-8 py-7">
                      <pre
                        className="font-mono-code text-[12.5px] leading-[1.7] whitespace-pre-wrap break-words m-0"
                        style={{ color: "var(--text-secondary)" }}
                      >
                        {selected.markdownContent}
                      </pre>
                    </div>
                  )}
                </div>
              ) : (
                <ChatPanel
                  messages={activeChatMessages}
                  isSending={streamingSessionId === selected.id}
                  canSend={isApiKeyValid && hasActiveModel}
                  subtitle="Saved lecture context loaded"
                  onSend={(text) => onSendHistoryChat(selected, text)}
                />
              )}
            </div>
          </>
        )}
      </section>
    </div>
  );
}
