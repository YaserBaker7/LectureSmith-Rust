import {
  FileText,
  Clock,
  SlidersHorizontal,
  Moon,
  Sun,
  Plus,
} from "lucide-react";
import type { HistorySessionDto, NavTab } from "../types";

interface SidebarProps {
  open: boolean;
  activeTab: NavTab;
  onSelectTab: (tab: NavTab) => void;
  sessions: HistorySessionDto[];
  activeSessionId: string | null;
  onQuickOpenSession: (session: HistorySessionDto) => void;
  onNewLecture: () => void;
  isApiKeyValid: boolean;
  apiStatusLabel: string;
  isDark: boolean;
  onToggleTheme: () => void;
}

function formatCompactDate(iso: string): string {
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return "";
  const now = new Date();
  const diffDays = Math.floor((now.getTime() - d.getTime()) / 86_400_000);
  if (diffDays === 0) return "Today";
  if (diffDays === 1) return "Yesterday";
  if (diffDays < 7) return `${diffDays}d ago`;
  return d.toLocaleDateString(undefined, { month: "short", day: "numeric" });
}

export function Sidebar({
  open,
  activeTab,
  onSelectTab,
  sessions,
  activeSessionId,
  onQuickOpenSession,
  onNewLecture,
  isApiKeyValid,
  apiStatusLabel,
  isDark,
  onToggleTheme,
}: SidebarProps) {
  if (!open) return null;

  const navItems: { id: NavTab; label: string; icon: typeof FileText; shortcut: string }[] = [
    { id: "studio", label: "Studio", icon: FileText, shortcut: "⌘1" },
    { id: "history", label: "History", icon: Clock, shortcut: "⌘2" },
    { id: "settings", label: "Settings", icon: SlidersHorizontal, shortcut: "⌘3" },
  ];

  const recent = sessions.slice(0, 8);

  return (
    <aside
      className="w-[232px] shrink-0 h-full flex flex-col border-r select-none"
      style={{
        backgroundColor: "var(--bg-shell)",
        borderColor: "var(--border-hairline)",
      }}
    >
      {/* Top action button (Codex "New thread" style) */}
      <div className="px-3 pt-3 pb-2">
        <button
          onClick={onNewLecture}
          className="w-full h-8 px-2.5 rounded-lg flex items-center justify-between text-[12.5px] font-medium transition-colors border cursor-pointer"
          style={{
            backgroundColor: "var(--bg-elevated)",
            borderColor: "var(--border-hairline)",
            color: "var(--text-primary)",
            boxShadow: "var(--shadow-card)",
          }}
          onMouseEnter={(e) => (e.currentTarget.style.backgroundColor = "var(--bg-hover)")}
          onMouseLeave={(e) => (e.currentTarget.style.backgroundColor = "var(--bg-elevated)")}
        >
          <span className="flex items-center gap-2">
            <Plus className="w-3.5 h-3.5" strokeWidth={2} />
            New lecture
          </span>
          <span className="text-[10.5px]" style={{ color: "var(--text-muted)" }}>
            Ctrl+N
          </span>
        </button>
      </div>

      {/* Primary Nav */}
      <nav className="px-2.5 py-1 space-y-0.5">
        {navItems.map((item) => {
          const Icon = item.icon;
          const active = activeTab === item.id;
          return (
            <button
              key={item.id}
              onClick={() => onSelectTab(item.id)}
              className="w-full h-8 px-2.5 rounded-lg flex items-center justify-between text-[13px] transition-colors cursor-pointer"
              style={{
                backgroundColor: active ? "var(--bg-hover)" : "transparent",
                color: active ? "var(--text-primary)" : "var(--text-secondary)",
                fontWeight: active ? 550 : 450,
              }}
              onMouseEnter={(e) => {
                if (!active) e.currentTarget.style.backgroundColor = "var(--bg-subtle)";
              }}
              onMouseLeave={(e) => {
                if (!active) e.currentTarget.style.backgroundColor = "transparent";
              }}
            >
              <span className="flex items-center gap-2.5">
                <Icon
                  className="w-[15px] h-[15px]"
                  strokeWidth={active ? 2 : 1.7}
                  style={{ color: active ? "var(--text-primary)" : "var(--text-muted)" }}
                />
                {item.label}
              </span>
              {item.id === "history" && sessions.length > 0 && (
                <span
                  className="text-[11px] tabular-nums px-1.5 py-0.2 rounded-md"
                  style={{ color: "var(--text-muted)" }}
                >
                  {sessions.length}
                </span>
              )}
            </button>
          );
        })}
      </nav>

      {/* Recent Lectures Thread List (Codex-style) */}
      <div className="flex-1 min-h-0 flex flex-col mt-4 px-2.5">
        <div
          className="px-2.5 pb-1.5 text-[11px] font-medium tracking-wide"
          style={{ color: "var(--text-muted)" }}
        >
          Recent lectures
        </div>

        <div className="flex-1 overflow-y-auto space-y-0.5 pr-0.5">
          {recent.length === 0 ? (
            <p
              className="px-2.5 py-2 text-[12px] leading-relaxed"
              style={{ color: "var(--text-faint)" }}
            >
              Generated notes will appear here for instant review.
            </p>
          ) : (
            recent.map((s) => {
              const title =
                s.lectureTitle ||
                s.slidesFileName.replace(/\.pdf$/i, "") ||
                "Lecture Notes";
              const isCurrent = activeSessionId === s.id && activeTab === "studio";
              return (
                <button
                  key={s.id}
                  onClick={() => onQuickOpenSession(s)}
                  className="w-full text-left px-2.5 py-1.5 rounded-lg transition-colors cursor-pointer group"
                  style={{
                    backgroundColor: isCurrent ? "var(--bg-hover)" : "transparent",
                  }}
                  onMouseEnter={(e) => {
                    if (!isCurrent) e.currentTarget.style.backgroundColor = "var(--bg-subtle)";
                  }}
                  onMouseLeave={(e) => {
                    if (!isCurrent) e.currentTarget.style.backgroundColor = "transparent";
                  }}
                >
                  <div
                    className="text-[12.5px] truncate leading-snug"
                    style={{
                      color: isCurrent ? "var(--text-primary)" : "var(--text-secondary)",
                      fontWeight: isCurrent ? 550 : 450,
                    }}
                  >
                    {title}
                  </div>
                  <div
                    className="flex items-center justify-between gap-2 mt-0.5 text-[11px]"
                    style={{ color: "var(--text-muted)" }}
                  >
                    <span className="truncate">{s.courseName || "General"}</span>
                    <span className="shrink-0 tabular-nums opacity-80">
                      {formatCompactDate(s.timestamp)}
                    </span>
                  </div>
                </button>
              );
            })
          )}
        </div>
      </div>

      {/* Bottom Quiet Status & Theme Bar */}
      <div
        className="p-2.5 border-t flex items-center gap-1.5"
        style={{ borderColor: "var(--border-subtle)" }}
      >
        <button
          onClick={() => onSelectTab("settings")}
          title={apiStatusLabel}
          className="flex-1 min-w-0 h-8 px-2.5 rounded-lg flex items-center gap-2 text-[11.5px] transition-colors cursor-pointer"
          style={{
            backgroundColor: "var(--bg-subtle)",
            color: "var(--text-secondary)",
          }}
          onMouseEnter={(e) => (e.currentTarget.style.backgroundColor = "var(--bg-hover)")}
          onMouseLeave={(e) => (e.currentTarget.style.backgroundColor = "var(--bg-subtle)")}
        >
          <span
            className="w-2 h-2 rounded-full shrink-0"
            style={{
              backgroundColor: isApiKeyValid ? "var(--accent-dot)" : "var(--accent-danger)",
            }}
          />
          <span className="truncate">{isApiKeyValid ? "Gemini ready" : "API key needed"}</span>
        </button>

        <button
          onClick={onToggleTheme}
          title={isDark ? "Switch to Light Mode" : "Switch to Dark Mode"}
          className="w-8 h-8 rounded-lg flex items-center justify-center transition-colors shrink-0 cursor-pointer"
          style={{
            backgroundColor: "var(--bg-subtle)",
            color: "var(--text-secondary)",
          }}
          onMouseEnter={(e) => (e.currentTarget.style.backgroundColor = "var(--bg-hover)")}
          onMouseLeave={(e) => (e.currentTarget.style.backgroundColor = "var(--bg-subtle)")}
        >
          {isDark ? (
            <Sun className="w-3.5 h-3.5" strokeWidth={1.75} />
          ) : (
            <Moon className="w-3.5 h-3.5" strokeWidth={1.75} />
          )}
        </button>
      </div>
    </aside>
  );
}
