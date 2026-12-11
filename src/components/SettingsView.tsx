import { useState } from "react";
import {
  Eye,
  EyeOff,
  CheckCircle2,
  AlertCircle,
  Loader2,
  Trash2,
  RotateCcw,
  ShieldCheck,
  ExternalLink,
} from "lucide-react";
import { api } from "../api";

interface SettingsViewProps {
  apiKey: string;
  onChangeApiKey: (val: string) => void;
  isApiKeyValid: boolean;
  isBusyValidating: boolean;
  apiKeyStatus: string;
  onSaveAndValidate: () => void;
  isDark: boolean;
  onSetTheme: (theme: "Dark" | "Light") => void;
  tokensThisWeek: number;
  tokensThisMonth: number;
  totalGenerations: number;
  importedFromLegacy: boolean;
  isGenerating: boolean;
  onResetComplete: () => void;
}

export function SettingsView(props: SettingsViewProps) {
  const [revealKey, setRevealKey] = useState(false);
  const [cleanupStatus, setCleanupStatus] = useState("");
  const [cleaningCache, setCleaningCache] = useState(false);
  const [confirmReset, setConfirmReset] = useState(false);
  const [resetMessage, setResetMessage] = useState("");

  const handleCleanupCache = async () => {
    setCleaningCache(true);
    setCleanupStatus("");
    try {
      const res = await api.cleanupCache();
      setCleanupStatus(res.message);
    } catch (e) {
      setCleanupStatus(String(e));
    } finally {
      setCleaningCache(false);
    }
  };

  const handleConfirmReset = async () => {
    try {
      await api.resetAllData();
      setConfirmReset(false);
      setCleanupStatus("");
      setResetMessage("LectureSmith Rust settings, history, and caches have been reset.");
      props.onResetComplete();
    } catch (e) {
      setResetMessage(String(e));
    }
  };

  return (
    <div
      className="flex-1 min-w-0 h-full overflow-y-auto"
      style={{ backgroundColor: "var(--bg-canvas)" }}
    >
      <div className="max-w-[660px] mx-auto px-8 py-6 space-y-6">
        <div>
          <h1
            className="text-[19px] font-semibold tracking-tight"
            style={{ color: "var(--text-primary)" }}
          >
            Settings
          </h1>
          <p className="text-[12.5px] mt-0.5" style={{ color: "var(--text-muted)" }}>
            Configure your Gemini credentials, appearance, and local storage.
          </p>
        </div>

        {/* Section 1: API Credentials */}
        <section className="space-y-3">
          <div className="flex items-center justify-between">
            <h2
              className="text-[12px] font-semibold uppercase tracking-[0.06em]"
              style={{ color: "var(--text-muted)" }}
            >
              Gemini API Key
            </h2>
            {props.importedFromLegacy && (
              <span
                className="text-[11px] flex items-center gap-1"
                style={{ color: "var(--accent-success)" }}
              >
                <ShieldCheck className="w-3.5 h-3.5" />
                Imported safely from LectureSmith
              </span>
            )}
          </div>

          <div
            className="rounded-2xl border p-5 space-y-4"
            style={{
              backgroundColor: "var(--bg-elevated)",
              borderColor: "var(--border-hairline)",
              boxShadow: "var(--shadow-card)",
            }}
          >
            <p className="text-[12.5px] leading-relaxed" style={{ color: "var(--text-secondary)" }}>
              Encrypted per-user via Windows DPAPI in{" "}
              <code className="font-mono-code text-[11.5px]">%APPDATA%\LectureSmithRust</code>.
              Sent only to Google&apos;s Gemini API via the <code className="font-mono-code text-[11.5px]">x-goog-api-key</code> header.
            </p>

            <div className="flex items-center gap-2">
              <div className="relative flex-1">
                <input
                  type={revealKey ? "text" : "password"}
                  value={props.apiKey}
                  onChange={(e) => props.onChangeApiKey(e.target.value)}
                  onKeyDown={(e) => {
                    if (e.key === "Enter") props.onSaveAndValidate();
                  }}
                  placeholder="AIzaSy..."
                  className="w-full h-9 pl-3 pr-9 rounded-lg border text-[13px] font-mono-code outline-none"
                  style={{
                    backgroundColor: "var(--bg-input)",
                    borderColor: "var(--border-hairline)",
                    color: "var(--text-primary)",
                  }}
                />
                <button
                  type="button"
                  onClick={() => setRevealKey((v) => !v)}
                  className="absolute right-2 top-1/2 -translate-y-1/2 w-6 h-6 rounded flex items-center justify-center cursor-pointer"
                  style={{ color: "var(--text-muted)" }}
                  title={revealKey ? "Hide key" : "Reveal key"}
                >
                  {revealKey ? <EyeOff className="w-3.5 h-3.5" /> : <Eye className="w-3.5 h-3.5" />}
                </button>
              </div>

              <button
                type="button"
                disabled={props.isBusyValidating}
                onClick={props.onSaveAndValidate}
                className="h-9 px-4 rounded-lg text-[12.5px] font-medium flex items-center gap-2 shrink-0 transition-all cursor-pointer active:scale-[0.98] disabled:opacity-50"
                style={{
                  backgroundColor: "var(--cta-bg)",
                  color: "var(--cta-fg)",
                }}
              >
                {props.isBusyValidating && <Loader2 className="w-3.5 h-3.5 animate-spin" />}
                <span>Save &amp; Validate</span>
              </button>
            </div>

            <div
              className="rounded-xl px-3.5 py-2.5 border flex items-center justify-between gap-3 text-[12px]"
              style={{
                backgroundColor: "var(--bg-subtle)",
                borderColor: "var(--border-subtle)",
              }}
            >
              <div className="flex items-center gap-2 min-w-0">
                {props.isBusyValidating ? (
                  <Loader2 className="w-3.5 h-3.5 animate-spin shrink-0" style={{ color: "var(--text-muted)" }} />
                ) : props.isApiKeyValid ? (
                  <CheckCircle2 className="w-3.5 h-3.5 shrink-0" style={{ color: "var(--accent-success)" }} />
                ) : (
                  <AlertCircle className="w-3.5 h-3.5 shrink-0" style={{ color: "var(--accent-danger)" }} />
                )}
                <span className="truncate" style={{ color: "var(--text-primary)" }}>
                  {props.apiKeyStatus}
                </span>
              </div>

              <a
                href="https://aistudio.google.com/apikey"
                target="_blank"
                rel="noreferrer"
                className="flex items-center gap-1 text-[11.5px] shrink-0 hover:underline"
                style={{ color: "var(--text-muted)" }}
              >
                <span>AI Studio</span>
                <ExternalLink className="w-3 h-3" />
              </a>
            </div>
          </div>
        </section>

        {/* Section 2: Appearance (Apple-style mini window cards) */}
        <section className="space-y-3">
          <h2
            className="text-[12px] font-semibold uppercase tracking-[0.06em]"
            style={{ color: "var(--text-muted)" }}
          >
            Appearance
          </h2>

          <div className="grid grid-cols-2 gap-3.5">
            {(
              [
                {
                  id: "Dark" as const,
                  title: "Dark",
                  desc: "Obsidian & graphite surfaces",
                  shell: "#0b0b0d",
                  canvas: "#141418",
                  line: "#2e2e36",
                  dot: "#f4f4f6",
                },
                {
                  id: "Light" as const,
                  title: "Light",
                  desc: "Crisp alabaster paper",
                  shell: "#f1f1f4",
                  canvas: "#ffffff",
                  line: "#e4e4e7",
                  dot: "#18181b",
                },
              ] as const
            ).map((opt) => {
              const active = (opt.id === "Dark") === props.isDark;
              return (
                <button
                  key={opt.id}
                  type="button"
                  onClick={() => props.onSetTheme(opt.id)}
                  className="text-left rounded-2xl border p-3.5 transition-all cursor-pointer space-y-3"
                  style={{
                    backgroundColor: "var(--bg-elevated)",
                    borderColor: active ? "var(--text-primary)" : "var(--border-hairline)",
                    boxShadow: "var(--shadow-card)",
                  }}
                >
                  {/* Mini macOS window mockup */}
                  <div
                    className="h-16 rounded-xl border overflow-hidden flex"
                    style={{
                      backgroundColor: opt.canvas,
                      borderColor: opt.line,
                    }}
                  >
                    <div
                      className="w-12 h-full border-r p-2 space-y-1.5"
                      style={{ backgroundColor: opt.shell, borderColor: opt.line }}
                    >
                      <div className="flex gap-1">
                        <span className="w-1.5 h-1.5 rounded-full opacity-40" style={{ backgroundColor: opt.dot }} />
                        <span className="w-1.5 h-1.5 rounded-full opacity-40" style={{ backgroundColor: opt.dot }} />
                      </div>
                      <div className="h-1.5 rounded-full w-7 opacity-25" style={{ backgroundColor: opt.dot }} />
                      <div className="h-1.5 rounded-full w-5 opacity-15" style={{ backgroundColor: opt.dot }} />
                    </div>
                    <div className="flex-1 p-2.5 space-y-2">
                      <div className="h-2 rounded-full w-20 opacity-80" style={{ backgroundColor: opt.dot }} />
                      <div className="h-1.5 rounded-full w-32 opacity-20" style={{ backgroundColor: opt.dot }} />
                      <div className="h-1.5 rounded-full w-24 opacity-20" style={{ backgroundColor: opt.dot }} />
                    </div>
                  </div>

                  <div className="flex items-center justify-between">
                    <div>
                      <div
                        className="text-[13px] font-semibold"
                        style={{ color: "var(--text-primary)" }}
                      >
                        {opt.title}
                      </div>
                      <div className="text-[11.5px]" style={{ color: "var(--text-muted)" }}>
                        {opt.desc}
                      </div>
                    </div>
                    {active && (
                      <CheckCircle2
                        className="w-4 h-4 shrink-0"
                        style={{ color: "var(--text-primary)" }}
                      />
                    )}
                  </div>
                </button>
              );
            })}
          </div>
        </section>

        {/* Section 3: Telemetry Summary */}
        <section className="space-y-3">
          <h2
            className="text-[12px] font-semibold uppercase tracking-[0.06em]"
            style={{ color: "var(--text-muted)" }}
          >
            Usage Summary
          </h2>

          <div
            className="grid grid-cols-3 rounded-2xl border divide-x"
            style={{
              backgroundColor: "var(--bg-elevated)",
              borderColor: "var(--border-hairline)",
            }}
          >
            {[
              { label: "This week", val: props.tokensThisWeek.toLocaleString(), unit: "tokens" },
              { label: "This month", val: props.tokensThisMonth.toLocaleString(), unit: "tokens" },
              { label: "Sessions logged", val: String(props.totalGenerations), unit: "runs" },
            ].map((stat) => (
              <div
                key={stat.label}
                className="p-4"
                style={{ borderColor: "var(--border-subtle)" }}
              >
                <div className="text-[11.5px]" style={{ color: "var(--text-muted)" }}>
                  {stat.label}
                </div>
                <div
                  className="text-[18px] font-semibold tabular-nums mt-1"
                  style={{ color: "var(--text-primary)" }}
                >
                  {stat.val}
                </div>
                <div className="text-[11px]" style={{ color: "var(--text-faint)" }}>
                  {stat.unit}
                </div>
              </div>
            ))}
          </div>
        </section>

        {/* Section 4: Storage & Maintenance */}
        <section className="space-y-3 pb-6">
          <h2
            className="text-[12px] font-semibold uppercase tracking-[0.06em]"
            style={{ color: "var(--text-muted)" }}
          >
            Storage &amp; Maintenance
          </h2>

          <div
            className="rounded-2xl border divide-y overflow-hidden"
            style={{
              backgroundColor: "var(--bg-elevated)",
              borderColor: "var(--border-hairline)",
            }}
          >
            {/* Clear Temp Cache */}
            <div className="p-4 flex items-center justify-between gap-4">
              <div className="min-w-0">
                <div className="text-[13px] font-medium" style={{ color: "var(--text-primary)" }}>
                  Clear temporary slide cache
                </div>
                <div className="text-[12px] mt-0.5" style={{ color: "var(--text-muted)" }}>
                  Removes cached PNG thumbnails in <code className="font-mono-code text-[11px]">%TEMP%\LectureSmithRust</code>.
                </div>
                {cleanupStatus && (
                  <div
                    className="text-[11.5px] mt-1.5"
                    style={{ color: "var(--accent-success)" }}
                  >
                    {cleanupStatus}
                  </div>
                )}
              </div>
              <button
                type="button"
                disabled={cleaningCache || props.isGenerating}
                onClick={handleCleanupCache}
                className="h-8 px-3 rounded-lg border text-[12px] font-medium flex items-center gap-1.5 shrink-0 cursor-pointer disabled:opacity-40"
                style={{
                  backgroundColor: "var(--bg-subtle)",
                  borderColor: "var(--border-hairline)",
                  color: "var(--text-primary)",
                }}
              >
                <Trash2 className="w-3.5 h-3.5" />
                <span>Clean Cache</span>
              </button>
            </div>

            {/* Reset App Data */}
            <div className="p-4 space-y-3" style={{ borderColor: "var(--border-subtle)" }}>
              <div className="flex items-center justify-between gap-4">
                <div className="min-w-0">
                  <div className="text-[13px] font-medium" style={{ color: "var(--text-primary)" }}>
                    Reset Rust app data &amp; settings
                  </div>
                  <div className="text-[12px] mt-0.5" style={{ color: "var(--text-muted)" }}>
                    Clears this app&apos;s API key, history, and caches. Your exported notes and original LectureSmith data are never touched.
                  </div>
                </div>
                {!confirmReset && (
                  <button
                    type="button"
                    disabled={props.isGenerating}
                    onClick={() => {
                      setConfirmReset(true);
                      setResetMessage("");
                    }}
                    className="h-8 px-3 rounded-lg border text-[12px] font-medium flex items-center gap-1.5 shrink-0 cursor-pointer disabled:opacity-40"
                    style={{
                      backgroundColor: "var(--bg-subtle)",
                      borderColor: "var(--border-hairline)",
                      color: "var(--accent-danger)",
                    }}
                  >
                    <RotateCcw className="w-3.5 h-3.5" />
                    <span>Reset Data</span>
                  </button>
                )}
              </div>

              {confirmReset && (
                <div
                  className="rounded-xl p-3 border flex items-center justify-between gap-3"
                  style={{
                    backgroundColor: "var(--accent-danger-bg)",
                    borderColor: "var(--accent-danger)",
                  }}
                >
                  <span className="text-[12px]" style={{ color: "var(--accent-danger)" }}>
                    Reset settings, encrypted key, and history? Exported notes remain safe.
                  </span>
                  <div className="flex items-center gap-1.5 shrink-0">
                    <button
                      onClick={() => setConfirmReset(false)}
                      className="h-7 px-2.5 rounded-lg text-[11.5px] font-medium cursor-pointer"
                      style={{
                        backgroundColor: "var(--bg-elevated)",
                        color: "var(--text-primary)",
                      }}
                    >
                      Cancel
                    </button>
                    <button
                      onClick={handleConfirmReset}
                      className="h-7 px-3 rounded-lg text-[11.5px] font-semibold cursor-pointer text-white"
                      style={{ backgroundColor: "var(--accent-danger)" }}
                    >
                      Yes, Reset
                    </button>
                  </div>
                </div>
              )}

              {resetMessage && (
                <div className="text-[11.5px]" style={{ color: "var(--accent-success)" }}>
                  {resetMessage}
                </div>
              )}
            </div>
          </div>
        </section>
      </div>
    </div>
  );
}
