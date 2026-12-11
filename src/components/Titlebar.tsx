import { Minus, Square, X, PanelLeft, Sparkles } from "lucide-react";
import { api } from "../api";
import type { NavTab } from "../types";

interface TitlebarProps {
  activeTab: NavTab;
  sidebarOpen: boolean;
  onToggleSidebar: () => void;
  isGenerating: boolean;
  progressMessage: string;
}

const TAB_LABELS: Record<NavTab, string> = {
  studio: "Studio",
  history: "History",
  settings: "Settings",
};

export function Titlebar({
  activeTab,
  sidebarOpen,
  onToggleSidebar,
  isGenerating,
  progressMessage,
}: TitlebarProps) {
  return (
    <header
      data-tauri-drag-region
      className="h-[38px] shrink-0 flex items-center justify-between px-3 select-none border-b"
      style={{
        backgroundColor: "var(--bg-shell)",
        borderColor: "var(--border-subtle)",
      }}
    >
      {/* Left: Sidebar toggle + Subtle brand breadcrumb */}
      <div className="flex items-center gap-2 min-w-0">
        <button
          onClick={onToggleSidebar}
          title={sidebarOpen ? "Collapse sidebar (Ctrl+B)" : "Expand sidebar (Ctrl+B)"}
          className="w-7 h-7 rounded-md flex items-center justify-center transition-colors cursor-pointer"
          style={{ color: "var(--text-secondary)" }}
          onMouseEnter={(e) => (e.currentTarget.style.backgroundColor = "var(--bg-hover)")}
          onMouseLeave={(e) => (e.currentTarget.style.backgroundColor = "transparent")}
        >
          <PanelLeft className="w-[15px] h-[15px]" strokeWidth={1.75} />
        </button>

        <div
          data-tauri-drag-region
          className="flex items-center gap-2 text-[12px] font-medium truncate"
          style={{ color: "var(--text-muted)" }}
        >
          <span
            className="w-4 h-4 rounded-[4px] flex items-center justify-center shrink-0 border"
            style={{
              backgroundColor: "var(--bg-elevated)",
              borderColor: "var(--border-hairline)",
            }}
          >
            <svg width="10" height="10" viewBox="0 0 16 16" fill="none">
              <rect x="2.5" y="2" width="11" height="12" rx="2" stroke="currentColor" strokeWidth="1.6" style={{ color: "var(--text-primary)" }} />
              <line x1="5" y1="6" x2="11" y2="6" stroke="currentColor" strokeWidth="1.4" strokeLinecap="round" style={{ color: "var(--text-primary)" }} />
              <line x1="5" y1="9" x2="9.5" y2="9" stroke="currentColor" strokeWidth="1.4" strokeLinecap="round" style={{ color: "var(--text-secondary)" }} />
            </svg>
          </span>
          <span style={{ color: "var(--text-secondary)" }}>LectureSmith</span>
          <span className="opacity-40">/</span>
          <span style={{ color: "var(--text-primary)" }}>{TAB_LABELS[activeTab]}</span>
        </div>
      </div>

      {/* Center: Quiet live generation pill when active */}
      <div data-tauri-drag-region className="flex-1 flex items-center justify-center px-4 min-w-0">
        {isGenerating && (
          <div
            className="flex items-center gap-2 px-2.5 py-1 rounded-full text-[11px] font-medium border"
            style={{
              backgroundColor: "var(--bg-elevated)",
              borderColor: "var(--border-hairline)",
              color: "var(--text-secondary)",
            }}
          >
            <Sparkles
              className="w-3 h-3 animate-pulse-soft shrink-0"
              style={{ color: "var(--accent-info)" }}
            />
            <span className="truncate max-w-[260px]">{progressMessage}</span>
          </div>
        )}
      </div>

      {/* Right: Crisp minimalist window controls */}
      <div className="flex items-center gap-0.5">
        <button
          onClick={() => api.windowControls.minimize()}
          aria-label="Minimize"
          className="w-8 h-7 rounded-md flex items-center justify-center transition-colors cursor-pointer"
          style={{ color: "var(--text-secondary)" }}
          onMouseEnter={(e) => (e.currentTarget.style.backgroundColor = "var(--bg-hover)")}
          onMouseLeave={(e) => (e.currentTarget.style.backgroundColor = "transparent")}
        >
          <Minus className="w-3.5 h-3.5" strokeWidth={1.75} />
        </button>
        <button
          onClick={() => api.windowControls.toggleMaximize()}
          aria-label="Maximize"
          className="w-8 h-7 rounded-md flex items-center justify-center transition-colors cursor-pointer"
          style={{ color: "var(--text-secondary)" }}
          onMouseEnter={(e) => (e.currentTarget.style.backgroundColor = "var(--bg-hover)")}
          onMouseLeave={(e) => (e.currentTarget.style.backgroundColor = "transparent")}
        >
          <Square className="w-3 h-3" strokeWidth={1.75} />
        </button>
        <button
          onClick={() => api.windowControls.close()}
          aria-label="Close"
          className="w-8 h-7 rounded-md flex items-center justify-center transition-colors cursor-pointer"
          style={{ color: "var(--text-secondary)" }}
          onMouseEnter={(e) => {
            e.currentTarget.style.backgroundColor = "var(--accent-danger)";
            e.currentTarget.style.color = "#ffffff";
          }}
          onMouseLeave={(e) => {
            e.currentTarget.style.backgroundColor = "transparent";
            e.currentTarget.style.color = "var(--text-secondary)";
          }}
        >
          <X className="w-3.5 h-3.5" strokeWidth={1.75} />
        </button>
      </div>
    </header>
  );
}
