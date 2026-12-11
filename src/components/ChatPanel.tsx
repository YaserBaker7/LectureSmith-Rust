import { useEffect, useRef, useState } from "react";
import { ArrowUp, Loader2, Sparkles, Copy, Check } from "lucide-react";
import type { ChatMessageDto } from "../types";
import { MarkdownRenderer } from "./MarkdownRenderer";
import { api } from "../api";

interface ChatPanelProps {
  messages: ChatMessageDto[];
  isSending: boolean;
  canSend: boolean;
  subtitle?: string;
  onSend: (text: string) => void;
}

const SUGGESTIONS = [
  "Summarize the 3 most exam-critical ideas",
  "Quiz me with 3 practice questions",
  "Explain the hardest formula simply",
];

export function ChatPanel({
  messages,
  isSending,
  canSend,
  subtitle = "Context-aware study assistant",
  onSend,
}: ChatPanelProps) {
  const [input, setInput] = useState("");
  const [copiedIdx, setCopiedIdx] = useState<number | null>(null);
  const bottomRef = useRef<HTMLDivElement>(null);
  const textareaRef = useRef<HTMLTextAreaElement>(null);

  useEffect(() => {
    bottomRef.current?.scrollIntoView({ behavior: "smooth" });
  }, [messages.length, messages[messages.length - 1]?.content]);

  const handleSubmit = () => {
    const trimmed = input.trim();
    if (!trimmed || isSending || !canSend) return;
    setInput("");
    if (textareaRef.current) {
      textareaRef.current.style.height = "auto";
    }
    onSend(trimmed);
  };

  const handleCopy = async (content: string, idx: number) => {
    await api.copyToClipboard(content);
    setCopiedIdx(idx);
    setTimeout(() => setCopiedIdx(null), 1500);
  };

  const showSuggestions = messages.length <= 1 && !isSending;

  return (
    <div
      className="h-full flex flex-col min-h-0"
      style={{ backgroundColor: "var(--bg-canvas)" }}
    >
      {/* Quiet Subheader */}
      <div
        className="h-10 shrink-0 px-4 flex items-center justify-between border-b"
        style={{ borderColor: "var(--border-subtle)" }}
      >
        <div className="flex items-center gap-2 min-w-0">
          <Sparkles className="w-3.5 h-3.5 shrink-0" style={{ color: "var(--text-muted)" }} />
          <span className="text-[12.5px] font-medium" style={{ color: "var(--text-primary)" }}>
            Follow-up Q&amp;A
          </span>
          <span className="text-[11.5px] truncate" style={{ color: "var(--text-muted)" }}>
            · {subtitle}
          </span>
        </div>

        {isSending && (
          <div className="flex items-center gap-1.5 text-[11px]" style={{ color: "var(--text-muted)" }}>
            <Loader2 className="w-3 h-3 animate-spin" />
            <span>Thinking</span>
          </div>
        )}
      </div>

      {/* Thread Stream */}
      <div className="flex-1 overflow-y-auto px-5 py-4">
        <div className="max-w-[680px] mx-auto space-y-5">
          {messages.map((msg, idx) => (
            <div key={idx} className={msg.isUser ? "flex justify-end" : "flex justify-start"}>
              {msg.isUser ? (
                <div
                  className="max-w-[82%] px-3.5 py-2.5 rounded-2xl text-[13.5px] leading-relaxed"
                  style={{
                    backgroundColor: "var(--bg-subtle)",
                    border: "1px solid var(--border-hairline)",
                    color: "var(--text-primary)",
                  }}
                >
                  {msg.content}
                </div>
              ) : (
                <div className="w-full group">
                  <div className="flex items-center justify-between mb-1">
                    <span
                      className="text-[11px] font-medium tracking-wide"
                      style={{ color: "var(--text-muted)" }}
                    >
                      Assistant
                    </span>
                    {msg.content && msg.content !== "…" && (
                      <button
                        onClick={() => handleCopy(msg.content, idx)}
                        className="opacity-0 group-hover:opacity-100 transition-opacity flex items-center gap-1 text-[11px] px-1.5 py-0.5 rounded cursor-pointer"
                        style={{ color: "var(--text-muted)" }}
                      >
                        {copiedIdx === idx ? (
                          <Check className="w-3 h-3" style={{ color: "var(--accent-success)" }} />
                        ) : (
                          <Copy className="w-3 h-3" />
                        )}
                      </button>
                    )}
                  </div>
                  {msg.content === "…" ? (
                    <div className="flex items-center gap-1.5 py-2">
                      <span
                        className="w-1.5 h-1.5 rounded-full animate-pulse-soft"
                        style={{ backgroundColor: "var(--text-muted)" }}
                      />
                      <span
                        className="w-1.5 h-1.5 rounded-full animate-pulse-soft [animation-delay:200ms]"
                        style={{ backgroundColor: "var(--text-muted)" }}
                      />
                      <span
                        className="w-1.5 h-1.5 rounded-full animate-pulse-soft [animation-delay:400ms]"
                        style={{ backgroundColor: "var(--text-muted)" }}
                      />
                    </div>
                  ) : (
                    <MarkdownRenderer markdown={msg.content} compact />
                  )}
                </div>
              )}
            </div>
          ))}

          {showSuggestions && canSend && (
            <div className="flex flex-wrap gap-1.5 pt-1">
              {SUGGESTIONS.map((s) => (
                <button
                  key={s}
                  onClick={() => onSend(s)}
                  className="text-[12px] px-3 py-1.5 rounded-full border transition-colors cursor-pointer"
                  style={{
                    backgroundColor: "var(--bg-subtle)",
                    borderColor: "var(--border-hairline)",
                    color: "var(--text-secondary)",
                  }}
                  onMouseEnter={(e) => {
                    e.currentTarget.style.backgroundColor = "var(--bg-hover)";
                    e.currentTarget.style.color = "var(--text-primary)";
                  }}
                  onMouseLeave={(e) => {
                    e.currentTarget.style.backgroundColor = "var(--bg-subtle)";
                    e.currentTarget.style.color = "var(--text-secondary)";
                  }}
                >
                  {s}
                </button>
              ))}
            </div>
          )}

          <div ref={bottomRef} />
        </div>
      </div>

      {/* Codex-style Floating Rounded Composer */}
      <div className="shrink-0 px-5 pb-4 pt-2">
        <div
          className="max-w-[680px] mx-auto rounded-2xl border flex items-end gap-2 p-2 pl-3.5 transition-all focus-within:border-[var(--border-strong)]"
          style={{
            backgroundColor: "var(--bg-elevated)",
            borderColor: "var(--border-hairline)",
            boxShadow: "var(--shadow-card)",
          }}
        >
          <textarea
            ref={textareaRef}
            rows={1}
            value={input}
            disabled={isSending || !canSend}
            placeholder={
              canSend
                ? "Ask a follow-up question..."
                : "Configure a valid Gemini API key in Settings to chat"
            }
            onChange={(e) => {
              setInput(e.target.value);
              e.target.style.height = "auto";
              e.target.style.height = `${Math.min(e.target.scrollHeight, 120)}px`;
            }}
            onKeyDown={(e) => {
              if (e.key === "Enter" && !e.shiftKey) {
                e.preventDefault();
                handleSubmit();
              }
            }}
            className="flex-1 bg-transparent resize-none outline-none !border-0 !shadow-none text-[13.5px] leading-relaxed py-1 max-h-[120px]"
            style={{ color: "var(--text-primary)" }}
          />

          <button
            onClick={handleSubmit}
            disabled={!input.trim() || isSending || !canSend}
            title="Send (Enter)"
            className="w-8 h-8 rounded-xl flex items-center justify-center shrink-0 transition-opacity cursor-pointer disabled:opacity-25 disabled:cursor-not-allowed"
            style={{
              backgroundColor: "var(--cta-bg)",
              color: "var(--cta-fg)",
            }}
          >
            {isSending ? (
              <Loader2 className="w-3.5 h-3.5 animate-spin" />
            ) : (
              <ArrowUp className="w-4 h-4" strokeWidth={2.2} />
            )}
          </button>
        </div>
        <div
          className="max-w-[680px] mx-auto mt-1.5 px-1 flex items-center justify-between text-[10.5px]"
          style={{ color: "var(--text-faint)" }}
        >
          <span>Enter to send · Shift+Enter for new line</span>
          <span>Grounded in lecture notes</span>
        </div>
      </div>
    </div>
  );
}
