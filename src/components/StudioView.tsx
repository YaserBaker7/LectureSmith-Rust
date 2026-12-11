import { useEffect, useRef, useState } from "react";
import {
  FileText,
  BookOpen,
  X,
  FolderOpen,
  SlidersHorizontal,
  Sparkles,
  Copy,
  Check,
  ExternalLink,
  Folder,
  MessageSquare,
  ChevronDown,
  EyeOff,
  Square,
  PanelLeftClose,
  PanelLeftOpen,
  Cpu,
  AlertCircle,
  CheckCircle2,
  BarChart3,
  Plus,
  List,
} from "lucide-react";
import type {
  ChatMessageDto,
  GeminiModelInfo,
  LectureMode,
  NoteLanguage,
  OutputFormat,
  SlideProcessingMode,
  TokenEstimate,
  UploadedBook,
  UploadedSlides,
} from "../types";
import { MarkdownRenderer } from "./MarkdownRenderer";
import { ChatPanel } from "./ChatPanel";
import { api } from "../api";

interface StudioViewProps {
  // Config
  courses: string[];
  selectedCourse: string;
  onChangeCourse: (c: string) => void;
  onRemoveCourse: (c: string) => void;
  selectedMode: LectureMode;
  onChangeMode: (m: LectureMode) => void;
  selectedLanguage: NoteLanguage;
  onChangeLanguage: (l: NoteLanguage) => void;
  models: GeminiModelInfo[];
  selectedModel: GeminiModelInfo | null;
  onSelectModel: (m: GeminiModelInfo) => void;
  slideProcessing: SlideProcessingMode;
  onChangeSlideProcessing: (m: SlideProcessingMode) => void;
  outputFormat: OutputFormat;
  onChangeOutputFormat: (f: OutputFormat) => void;
  enableThinking: boolean;
  onToggleThinking: (v: boolean) => void;
  outputPath: string;
  onChangeOutputPath: (p: string) => void;
  extraNotes: string;
  onChangeExtraNotes: (s: string) => void;

  // Materials
  slidesFile: UploadedSlides | null;
  onPickSlides: () => void;
  onRemoveSlides: () => void;
  bookFiles: UploadedBook[];
  onPickBooks: () => void;
  onRemoveBook: (idx: number) => void;
  onUpdateBookChapter: (idx: number, chapter: string) => void;
  skippedSlides: number[];
  onOpenSkipSlides: () => void;
  dragTarget: "slides" | "books" | null;

  // Generation & preview
  isApiKeyValid: boolean;
  isGenerating: boolean;
  canGenerate: boolean;
  blockedReason: string;
  progressPercent: number;
  progressMessage: string;
  statusMessage: string;
  isStatusError: boolean;
  tokenEstimate: TokenEstimate | null;
  isEstimating: boolean;
  liveMarkdown: string;
  slideImagePaths: string[];
  lastOutputFilePath: string;
  tokensThisWeek: number;
  tokensThisMonth: number;
  onGenerate: () => void;
  onCancelGeneration: () => void;

  // Follow-up Chat
  isChatOpen: boolean;
  onToggleChat: () => void;
  chatMessages: ChatMessageDto[];
  isChatSending: boolean;
  onSendChat: (text: string) => void;
}

const SLIDE_PROCESSING_HELP: Record<SlideProcessingMode, string> = {
  TextOnly: "Extracts native PDF text — fastest with minimal token usage.",
  OcrEnhanced: "Adds local OCR scanning to catch embedded screenshots and equations.",
  VisionAI: "Sends rendered slide images to Gemini — understands diagrams and charts.",
};

function formatTokens(n: number): string {
  if (n >= 1_000_000) return `${(n / 1_000_000).toFixed(1)}M`;
  if (n >= 1_000) return `${(n / 1_000).toFixed(1)}k`;
  return String(n);
}

function SegmentedControl<T extends string>({
  options,
  value,
  onChange,
}: {
  options: { value: T; label: string }[];
  value: T;
  onChange: (v: T) => void;
}) {
  return (
    <div
      className="grid p-0.5 rounded-[9px] border"
      style={{
        gridTemplateColumns: `repeat(${options.length}, minmax(0, 1fr))`,
        backgroundColor: "var(--bg-subtle)",
        borderColor: "var(--border-subtle)",
      }}
    >
      {options.map((opt) => {
        const active = opt.value === value;
        return (
          <button
            key={opt.value}
            type="button"
            onClick={() => onChange(opt.value)}
            className="h-7 px-2 rounded-[7px] text-[12px] transition-all cursor-pointer truncate"
            style={{
              backgroundColor: active ? "var(--bg-elevated)" : "transparent",
              color: active ? "var(--text-primary)" : "var(--text-secondary)",
              fontWeight: active ? 550 : 450,
              boxShadow: active ? "var(--shadow-card)" : "none",
            }}
          >
            {opt.label}
          </button>
        );
      })}
    </div>
  );
}

export function StudioView(props: StudioViewProps) {
  const [inspectorOpen, setInspectorOpen] = useState(true);
  const [previewMode, setPreviewMode] = useState<"rendered" | "raw">("rendered");
  const [copiedNotes, setCopiedNotes] = useState(false);
  const [modelMenuOpen, setModelMenuOpen] = useState(false);
  const [courseMenuOpen, setCourseMenuOpen] = useState(false);
  const [statsOpen, setStatsOpen] = useState(false);
  const [outlineOpen, setOutlineOpen] = useState(false);
  const [showExtra, setShowExtra] = useState(false);
  const [chatWidth, setChatWidth] = useState(420);
  const resizingChatRef = useRef(false);
  const outlineRef = useRef<HTMLDivElement>(null);

  const slideOutline = (() => {
    const items: { num: number; title: string }[] = [];
    const re = /^##\s+(?:Slide|Slides|Dias)\s+(\d+)\s*[—–\-:]\s*(.+)$/gim;
    let m: RegExpExecArray | null;
    while ((m = re.exec(props.liveMarkdown)) !== null) {
      const cleanTitle = m[2]
        .trim()
        .replace(/\$([^$]+)\$/g, "$1")
        .replace(/\\hat\{([^}]+)\}/g, "$1̂")
        .replace(/\\(?:text|mathrm|mathbf|mathit)\{([^}]+)\}/g, "$1");
      items.push({ num: parseInt(m[1], 10), title: cleanTitle });
    }
    return items;
  })();

  useEffect(() => {
    const onMove = (e: MouseEvent) => {
      if (!resizingChatRef.current) return;
      const next = Math.max(330, Math.min(620, window.innerWidth - e.clientX));
      setChatWidth(next);
    };
    const onUp = () => {
      resizingChatRef.current = false;
      document.body.style.cursor = "";
    };
    window.addEventListener("mousemove", onMove);
    window.addEventListener("mouseup", onUp);
    return () => {
      window.removeEventListener("mousemove", onMove);
      window.removeEventListener("mouseup", onUp);
    };
  }, []);

  const modelDropdownRef = useRef<HTMLDivElement>(null);
  const courseDropdownRef = useRef<HTMLDivElement>(null);
  const statsRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    const onDown = (e: MouseEvent) => {
      if (modelDropdownRef.current && !modelDropdownRef.current.contains(e.target as Node)) {
        setModelMenuOpen(false);
      }
      if (courseDropdownRef.current && !courseDropdownRef.current.contains(e.target as Node)) {
        setCourseMenuOpen(false);
      }
      if (statsRef.current && !statsRef.current.contains(e.target as Node)) {
        setStatsOpen(false);
      }
      if (outlineRef.current && !outlineRef.current.contains(e.target as Node)) {
        setOutlineOpen(false);
      }
    };
    window.addEventListener("mousedown", onDown);
    return () => window.removeEventListener("mousedown", onDown);
  }, []);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "i") {
        e.preventDefault();
        setInspectorOpen((v) => !v);
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);

  const handleCopyNotes = async () => {
    if (!props.liveMarkdown) return;
    await api.copyToClipboard(props.liveMarkdown);
    setCopiedNotes(true);
    setTimeout(() => setCopiedNotes(false), 1600);
  };

  const handleBrowseFolder = async () => {
    const folder = await api.pickOutputFolder();
    if (folder) props.onChangeOutputPath(folder);
  };

  const hasNotes = props.liveMarkdown.trim().length > 0;
  const filteredCourses = props.courses.filter((c) =>
    c.toLowerCase().includes(props.selectedCourse.trim().toLowerCase())
  );

  const handleToggleChatSmart = () => {
    const nextOpen = !props.isChatOpen;
    if (nextOpen && inspectorOpen && window.innerWidth < 1560) {
      setInspectorOpen(false);
    }
    props.onToggleChat();
  };

  return (
    <div className="flex-1 min-w-0 h-full flex overflow-hidden">
      {/* ═══════ LEFT CONFIGURATION INSPECTOR (Apple/Codex clean hairline rail) ═══════ */}
      {inspectorOpen && (
        <section
          className="w-[336px] shrink-0 h-full flex flex-col border-r"
          style={{
            backgroundColor: "var(--bg-inspector)",
            borderColor: "var(--border-hairline)",
          }}
        >
          {/* Inspector Scroll Body */}
          <div className="flex-1 overflow-y-auto px-4 py-3.5 space-y-4">
            {/* Section 1: Materials */}
            <div className="space-y-2.5">
              <div className="flex items-center justify-between">
                <span
                  className="text-[11px] font-semibold uppercase tracking-[0.06em]"
                  style={{ color: "var(--text-muted)" }}
                >
                  Materials
                </span>
                {props.slidesFile && (
                  <button
                    onClick={props.onOpenSkipSlides}
                    className="text-[11.5px] font-medium flex items-center gap-1 px-2 py-0.5 rounded-md transition-colors cursor-pointer"
                    style={{
                      backgroundColor:
                        props.skippedSlides.length > 0
                          ? "var(--accent-danger-bg)"
                          : "var(--bg-subtle)",
                      color:
                        props.skippedSlides.length > 0
                          ? "var(--accent-danger)"
                          : "var(--text-secondary)",
                    }}
                  >
                    <EyeOff className="w-3 h-3" />
                    <span>
                      {props.skippedSlides.length > 0
                        ? `${props.skippedSlides.length} skipped`
                        : "Skip slides"}
                    </span>
                  </button>
                )}
              </div>

              {/* Slides PDF Dropzone / Active Chip */}
              {!props.slidesFile ? (
                <button
                  type="button"
                  id="slides-dropzone"
                  onClick={props.onPickSlides}
                  className="w-full rounded-xl border border-dashed px-4 py-5 flex flex-col items-center justify-center gap-1.5 transition-all cursor-pointer text-center"
                  style={{
                    backgroundColor:
                      props.dragTarget === "slides" ? "var(--bg-hover)" : "var(--bg-subtle)",
                    borderColor:
                      props.dragTarget === "slides"
                        ? "var(--text-primary)"
                        : "var(--border-strong)",
                  }}
                  onMouseEnter={(e) => (e.currentTarget.style.backgroundColor = "var(--bg-hover)")}
                  onMouseLeave={(e) =>
                    (e.currentTarget.style.backgroundColor =
                      props.dragTarget === "slides" ? "var(--bg-hover)" : "var(--bg-subtle)")
                  }
                >
                  <div
                    className="w-8 h-8 rounded-lg flex items-center justify-center border mb-0.5"
                    style={{
                      backgroundColor: "var(--bg-elevated)",
                      borderColor: "var(--border-hairline)",
                      color: "var(--text-secondary)",
                    }}
                  >
                    <FileText className="w-4 h-4" strokeWidth={1.7} />
                  </div>
                  <div
                    className="text-[12.5px] font-medium"
                    style={{ color: "var(--text-primary)" }}
                  >
                    Drop lecture slides PDF
                  </div>
                  <div className="text-[11px]" style={{ color: "var(--text-muted)" }}>
                    or click to browse from disk
                  </div>
                </button>
              ) : (
                <div
                  className="rounded-xl border px-3 py-2.5 flex items-center gap-2.5"
                  style={{
                    backgroundColor: "var(--bg-subtle)",
                    borderColor: "var(--border-hairline)",
                  }}
                >
                  <div
                    className="w-7 h-7 rounded-lg flex items-center justify-center shrink-0 border"
                    style={{
                      backgroundColor: "var(--bg-elevated)",
                      borderColor: "var(--border-subtle)",
                      color: "var(--text-primary)",
                    }}
                  >
                    <FileText className="w-3.5 h-3.5" strokeWidth={1.8} />
                  </div>
                  <div className="min-w-0 flex-1">
                    <div
                      className="text-[12.5px] font-medium truncate"
                      style={{ color: "var(--text-primary)" }}
                      title={props.slidesFile.fileName}
                    >
                      {props.slidesFile.fileName}
                    </div>
                    <div className="text-[11px] tabular-nums" style={{ color: "var(--text-muted)" }}>
                      {props.tokenEstimate
                        ? `${props.tokenEstimate.slideCount} slides`
                        : props.isEstimating
                          ? "Reading PDF..."
                          : "Lecture slides"}
                    </div>
                  </div>
                  <button
                    onClick={props.onRemoveSlides}
                    title="Remove slides"
                    className="w-6 h-6 rounded-md flex items-center justify-center transition-colors cursor-pointer"
                    style={{ color: "var(--text-muted)" }}
                    onMouseEnter={(e) => {
                      e.currentTarget.style.backgroundColor = "var(--bg-hover)";
                      e.currentTarget.style.color = "var(--text-primary)";
                    }}
                    onMouseLeave={(e) => {
                      e.currentTarget.style.backgroundColor = "transparent";
                      e.currentTarget.style.color = "var(--text-muted)";
                    }}
                  >
                    <X className="w-3.5 h-3.5" />
                  </button>
                </div>
              )}

              {/* Reference Books */}
              <div className="space-y-1.5">
                {props.bookFiles.map((book, idx) => (
                  <div
                    key={`${book.filePath}-${idx}`}
                    className="rounded-lg border px-2.5 py-2 flex items-center gap-2"
                    style={{
                      backgroundColor: "var(--bg-subtle)",
                      borderColor: "var(--border-subtle)",
                    }}
                  >
                    <BookOpen
                      className="w-3.5 h-3.5 shrink-0"
                      style={{ color: "var(--text-muted)" }}
                    />
                    <span
                      className="text-[12px] truncate flex-1 min-w-0"
                      style={{ color: "var(--text-primary)" }}
                      title={book.fileName}
                    >
                      {book.fileName}
                    </span>
                    <input
                      type="text"
                      value={book.chapterInfo}
                      onChange={(e) => props.onUpdateBookChapter(idx, e.target.value)}
                      placeholder="p305-340"
                      title="Page range or chapter (e.g. Ch 4, p120-145)"
                      className="w-[86px] h-6 px-2 rounded-md border text-[11px] outline-none font-mono-code"
                      style={{
                        backgroundColor: "var(--bg-input)",
                        borderColor: "var(--border-hairline)",
                        color: "var(--text-primary)",
                      }}
                    />
                    <button
                      onClick={() => props.onRemoveBook(idx)}
                      className="w-5 h-5 rounded flex items-center justify-center cursor-pointer"
                      style={{ color: "var(--text-muted)" }}
                    >
                      <X className="w-3 h-3" />
                    </button>
                  </div>
                ))}

                <button
                  type="button"
                  id="books-dropzone"
                  onClick={props.onPickBooks}
                  className="w-full h-8 px-2.5 rounded-lg border border-dashed flex items-center justify-center gap-1.5 text-[12px] transition-colors cursor-pointer"
                  style={{
                    backgroundColor:
                      props.dragTarget === "books" ? "var(--bg-hover)" : "transparent",
                    borderColor:
                      props.dragTarget === "books"
                        ? "var(--text-primary)"
                        : "var(--border-hairline)",
                    color: "var(--text-secondary)",
                  }}
                  onMouseEnter={(e) => (e.currentTarget.style.backgroundColor = "var(--bg-subtle)")}
                  onMouseLeave={(e) =>
                    (e.currentTarget.style.backgroundColor =
                      props.dragTarget === "books" ? "var(--bg-hover)" : "transparent")
                  }
                >
                  <Plus className="w-3.5 h-3.5" />
                  <span>Attach reference book PDF</span>
                </button>
              </div>
            </div>

            <div className="h-px" style={{ backgroundColor: "var(--border-subtle)" }} />

            {/* Section 2: Study Engine */}
            <div className="space-y-3">
              <span
                className="block text-[11px] font-semibold uppercase tracking-[0.06em]"
                style={{ color: "var(--text-muted)" }}
              >
                Study Engine
              </span>

              {/* Course Combobox */}
              <div className="space-y-1.5 relative" ref={courseDropdownRef}>
                <label className="text-[11.5px] font-medium" style={{ color: "var(--text-secondary)" }}>
                  Course
                </label>
                <div className="relative">
                  <input
                    type="text"
                    value={props.selectedCourse}
                    onFocus={() => setCourseMenuOpen(true)}
                    onChange={(e) => props.onChangeCourse(e.target.value)}
                    placeholder="e.g., Algorithms & Data Structures"
                    className="w-full h-8.5 pl-3 pr-8 rounded-lg border text-[12.5px] outline-none transition-colors"
                    style={{
                      backgroundColor: "var(--bg-input)",
                      borderColor: "var(--border-hairline)",
                      color: "var(--text-primary)",
                    }}
                  />
                  {props.courses.length > 0 && (
                    <button
                      type="button"
                      onClick={() => setCourseMenuOpen((v) => !v)}
                      className="absolute right-1.5 top-1/2 -translate-y-1/2 w-6 h-6 rounded flex items-center justify-center cursor-pointer"
                      style={{ color: "var(--text-muted)" }}
                    >
                      <ChevronDown className="w-3.5 h-3.5" />
                    </button>
                  )}
                </div>

                {courseMenuOpen && filteredCourses.length > 0 && (
                  <div
                    className="absolute left-0 right-0 top-[calc(100%+4px)] z-30 rounded-xl border p-1 max-h-44 overflow-y-auto"
                    style={{
                      backgroundColor: "var(--bg-elevated)",
                      borderColor: "var(--border-hairline)",
                      boxShadow: "var(--shadow-popover)",
                    }}
                  >
                    {filteredCourses.map((c) => (
                      <div
                        key={c}
                        className="flex items-center justify-between gap-1 px-2.5 py-1.5 rounded-lg text-[12.5px] cursor-pointer group"
                        style={{ color: "var(--text-primary)" }}
                        onMouseEnter={(e) =>
                          (e.currentTarget.style.backgroundColor = "var(--bg-hover)")
                        }
                        onMouseLeave={(e) =>
                          (e.currentTarget.style.backgroundColor = "transparent")
                        }
                        onClick={() => {
                          props.onChangeCourse(c);
                          setCourseMenuOpen(false);
                        }}
                      >
                        <span className="truncate">{c}</span>
                        <button
                          type="button"
                          onClick={(e) => {
                            e.stopPropagation();
                            props.onRemoveCourse(c);
                          }}
                          className="opacity-0 group-hover:opacity-100 w-5 h-5 rounded flex items-center justify-center cursor-pointer"
                          style={{ color: "var(--text-muted)" }}
                          title="Remove from history"
                        >
                          <X className="w-3 h-3" />
                        </button>
                      </div>
                    ))}
                  </div>
                )}
              </div>

              {/* Lecture Mode */}
              <div className="space-y-1.5">
                <label className="text-[11.5px] font-medium" style={{ color: "var(--text-secondary)" }}>
                  Depth
                </label>
                <SegmentedControl<LectureMode>
                  value={props.selectedMode}
                  onChange={props.onChangeMode}
                  options={[
                    { value: "MissedLecture", label: "Missed · Detailed" },
                    { value: "AttendedLecture", label: "Attended · Concise" },
                  ]}
                />
              </div>

              {/* Language */}
              <div className="space-y-1.5">
                <label className="text-[11.5px] font-medium" style={{ color: "var(--text-secondary)" }}>
                  Language
                </label>
                <SegmentedControl<NoteLanguage>
                  value={props.selectedLanguage}
                  onChange={props.onChangeLanguage}
                  options={[
                    { value: "Auto", label: "Auto" },
                    { value: "English", label: "English" },
                    { value: "Danish", label: "Dansk" },
                  ]}
                />
              </div>

              {/* Custom Sleek Model Selector */}
              <div className="space-y-1.5 relative" ref={modelDropdownRef}>
                <label className="text-[11.5px] font-medium" style={{ color: "var(--text-secondary)" }}>
                  Model
                </label>
                <button
                  type="button"
                  onClick={() => props.models.length > 0 && setModelMenuOpen((v) => !v)}
                  className="w-full h-9 px-3 rounded-lg border flex items-center justify-between gap-2 text-left transition-colors cursor-pointer"
                  style={{
                    backgroundColor: "var(--bg-input)",
                    borderColor: "var(--border-hairline)",
                  }}
                >
                  <span className="flex items-center gap-2 min-w-0">
                    <span
                      className="w-1.5 h-1.5 rounded-full shrink-0"
                      style={{
                        backgroundColor: !props.selectedModel
                          ? "var(--text-faint)"
                          : props.selectedModel.isFree
                            ? "var(--accent-dot)"
                            : "var(--accent-info)",
                      }}
                    />
                    <span
                      className="text-[12.5px] font-medium truncate"
                      style={{ color: "var(--text-primary)" }}
                    >
                      {props.selectedModel?.displayName || "No model available"}
                    </span>
                  </span>
                  <ChevronDown
                    className="w-3.5 h-3.5 shrink-0"
                    style={{ color: "var(--text-muted)" }}
                  />
                </button>
                <p className="text-[11px] leading-snug" style={{ color: "var(--text-muted)" }}>
                  {props.selectedModel?.pricingSummary ||
                    (props.isApiKeyValid ? "Select a text model" : "Add a Gemini API key in Settings")}
                </p>

                {modelMenuOpen && props.models.length > 0 && (
                  <div
                    className="absolute left-0 right-0 top-[calc(100%-14px)] z-30 rounded-xl border p-1 max-h-64 overflow-y-auto"
                    style={{
                      backgroundColor: "var(--bg-elevated)",
                      borderColor: "var(--border-hairline)",
                      boxShadow: "var(--shadow-popover)",
                    }}
                  >
                    {props.models.map((m) => {
                      const active = props.selectedModel?.id === m.id;
                      return (
                        <button
                          key={m.id}
                          type="button"
                          onClick={() => {
                            props.onSelectModel(m);
                            setModelMenuOpen(false);
                          }}
                          className="w-full text-left px-2.5 py-2 rounded-lg transition-colors flex items-center justify-between gap-2 cursor-pointer"
                          style={{
                            backgroundColor: active ? "var(--bg-hover)" : "transparent",
                          }}
                          onMouseEnter={(e) => {
                            if (!active) e.currentTarget.style.backgroundColor = "var(--bg-subtle)";
                          }}
                          onMouseLeave={(e) => {
                            if (!active) e.currentTarget.style.backgroundColor = "transparent";
                          }}
                        >
                          <div className="min-w-0">
                            <div className="flex items-center gap-1.5">
                              <span
                                className="w-1.5 h-1.5 rounded-full shrink-0"
                                style={{
                                  backgroundColor: m.isFree
                                    ? "var(--accent-dot)"
                                    : "var(--accent-info)",
                                }}
                              />
                              <span
                                className="text-[12.5px] font-medium truncate"
                                style={{ color: "var(--text-primary)" }}
                              >
                                {m.displayName}
                              </span>
                              {m.isDeprecated && (
                                <span
                                  className="text-[10px] px-1.5 py-0.2 rounded"
                                  style={{
                                    backgroundColor: "var(--accent-warn-bg)",
                                    color: "var(--accent-warn)",
                                  }}
                                >
                                  Legacy
                                </span>
                              )}
                            </div>
                            <div
                              className="text-[10.5px] truncate mt-0.5 pl-3"
                              style={{ color: "var(--text-muted)" }}
                            >
                              {m.pricingSummary || (m.isFree ? "Free Tier" : "Paid Tier")}
                            </div>
                          </div>
                          {active && (
                            <Check
                              className="w-3.5 h-3.5 shrink-0"
                              style={{ color: "var(--text-primary)" }}
                            />
                          )}
                        </button>
                      );
                    })}
                  </div>
                )}
              </div>

              {/* Slide Intake Mode */}
              <div className="space-y-1.5">
                <label className="text-[11.5px] font-medium" style={{ color: "var(--text-secondary)" }}>
                  Slide Intake
                </label>
                <SegmentedControl<SlideProcessingMode>
                  value={props.slideProcessing}
                  onChange={props.onChangeSlideProcessing}
                  options={[
                    { value: "TextOnly", label: "Text" },
                    { value: "OcrEnhanced", label: "OCR" },
                    { value: "VisionAI", label: "Vision" },
                  ]}
                />
                <p className="text-[11px] leading-snug" style={{ color: "var(--text-muted)" }}>
                  {SLIDE_PROCESSING_HELP[props.slideProcessing]}
                </p>
              </div>

              {/* Export Format */}
              <div className="space-y-1.5">
                <label className="text-[11.5px] font-medium" style={{ color: "var(--text-secondary)" }}>
                  Export Format
                </label>
                <SegmentedControl<OutputFormat>
                  value={props.outputFormat}
                  onChange={props.onChangeOutputFormat}
                  options={[
                    { value: "Obsidian", label: "Obsidian .md" },
                    { value: "HTML", label: "HTML" },
                    { value: "PDF", label: "PDF" },
                  ]}
                />
              </div>

              {/* macOS Toggle Switch: AI Reasoning / Thinking */}
              <div className="flex items-center justify-between gap-3 pt-0.5">
                <div className="min-w-0">
                  <div className="text-[12.5px] font-medium" style={{ color: "var(--text-primary)" }}>
                    Deep reasoning
                  </div>
                  <div className="text-[11px]" style={{ color: "var(--text-muted)" }}>
                    Dynamic thinking budget on Gemini 2.5+
                  </div>
                </div>
                <button
                  type="button"
                  role="switch"
                  aria-checked={props.enableThinking}
                  onClick={() => props.onToggleThinking(!props.enableThinking)}
                  className="w-9 h-5 rounded-full p-0.5 transition-colors shrink-0 cursor-pointer flex items-center"
                  style={{
                    backgroundColor: props.enableThinking ? "var(--cta-bg)" : "var(--bg-active)",
                    justifyContent: props.enableThinking ? "flex-end" : "flex-start",
                  }}
                >
                  <span
                    className="w-4 h-4 rounded-full block transition-transform"
                    style={{
                      backgroundColor: props.enableThinking ? "var(--cta-fg)" : "var(--bg-elevated)",
                    }}
                  />
                </button>
              </div>
            </div>

            <div className="h-px" style={{ backgroundColor: "var(--border-subtle)" }} />

            {/* Section 3: Destination & Instructions */}
            <div className="space-y-3">
              <div className="space-y-1.5">
                <label className="text-[11.5px] font-medium" style={{ color: "var(--text-secondary)" }}>
                  Save folder
                </label>
                <div className="flex items-center gap-1.5">
                  <input
                    type="text"
                    value={props.outputPath}
                    onChange={(e) => props.onChangeOutputPath(e.target.value)}
                    placeholder="Choose destination folder..."
                    className="flex-1 min-w-0 h-8 px-2.5 rounded-lg border text-[12px] outline-none truncate"
                    style={{
                      backgroundColor: "var(--bg-input)",
                      borderColor: "var(--border-hairline)",
                      color: "var(--text-primary)",
                    }}
                  />
                  <button
                    type="button"
                    onClick={handleBrowseFolder}
                    className="h-8 px-2.5 rounded-lg border text-[12px] font-medium flex items-center gap-1.5 shrink-0 transition-colors cursor-pointer"
                    style={{
                      backgroundColor: "var(--bg-subtle)",
                      borderColor: "var(--border-hairline)",
                      color: "var(--text-primary)",
                    }}
                  >
                    <FolderOpen className="w-3.5 h-3.5" />
                    <span>Browse</span>
                  </button>
                </div>
              </div>

              <div>
                <button
                  type="button"
                  onClick={() => setShowExtra((v) => !v)}
                  className="text-[11.5px] font-medium flex items-center gap-1.5 cursor-pointer"
                  style={{ color: "var(--text-secondary)" }}
                >
                  <SlidersHorizontal className="w-3 h-3" />
                  <span>Custom instructions</span>
                  {props.extraNotes.trim() && (
                    <span
                      className="w-1.5 h-1.5 rounded-full"
                      style={{ backgroundColor: "var(--accent-info)" }}
                    />
                  )}
                </button>
                {(showExtra || props.extraNotes.trim().length > 0) && (
                  <textarea
                    rows={3}
                    value={props.extraNotes}
                    onChange={(e) => props.onChangeExtraNotes(e.target.value)}
                    placeholder="e.g., Focus heavily on mathematical derivations and common exam pitfalls..."
                    className="mt-2 w-full p-2.5 rounded-lg border text-[12px] leading-relaxed outline-none resize-none"
                    style={{
                      backgroundColor: "var(--bg-input)",
                      borderColor: "var(--border-hairline)",
                      color: "var(--text-primary)",
                    }}
                  />
                )}
              </div>
            </div>
          </div>

          {/* Sticky Bottom Generate Action Bar */}
          <div
            className="shrink-0 px-4 py-3 border-t space-y-2"
            style={{
              backgroundColor: "var(--bg-inspector)",
              borderColor: "var(--border-hairline)",
            }}
          >
            {props.tokenEstimate && (
              <div
                className="flex items-center justify-between text-[11.5px] tabular-nums"
                style={{ color: "var(--text-muted)" }}
              >
                <span>
                  ~{formatTokens(props.tokenEstimate.estimatedTokens)} input tokens
                  {props.tokenEstimate.includesVision ? " · Vision" : ""}
                </span>
                <span>{props.tokenEstimate.slideCount} slides</span>
              </div>
            )}

            {!props.isGenerating ? (
              <button
                type="button"
                disabled={!props.canGenerate}
                onClick={props.onGenerate}
                className="w-full h-10 rounded-xl text-[13px] font-semibold flex items-center justify-center gap-2 transition-all cursor-pointer active:scale-[0.985] disabled:opacity-35 disabled:cursor-not-allowed"
                style={{
                  backgroundColor: "var(--cta-bg)",
                  color: "var(--cta-fg)",
                }}
              >
                <Sparkles className="w-3.5 h-3.5" strokeWidth={2.2} />
                <span>Generate Lecture Notes</span>
              </button>
            ) : (
              <button
                type="button"
                onClick={props.onCancelGeneration}
                className="w-full h-10 rounded-xl text-[13px] font-medium flex items-center justify-center gap-2 border transition-colors cursor-pointer"
                style={{
                  backgroundColor: "var(--accent-danger-bg)",
                  borderColor: "var(--accent-danger)",
                  color: "var(--accent-danger)",
                }}
              >
                <Square className="w-3 h-3 fill-current" />
                <span>Stop Generation ({props.progressPercent}%)</span>
              </button>
            )}

            {!props.canGenerate && !props.isGenerating && props.blockedReason && (
              <p className="text-[11px] text-center truncate" style={{ color: "var(--text-muted)" }}>
                {props.blockedReason}
              </p>
            )}
          </div>
        </section>
      )}

      {/* ═══════ RIGHT READING & INTERACTIVE Q&A CANVAS ═══════ */}
      <section
        className="flex-1 min-w-0 h-full flex flex-col relative"
        style={{ backgroundColor: "var(--bg-canvas)" }}
      >
        {/* Hairline streaming progress bar */}
        {props.isGenerating && (
          <div
            className="h-[2px] w-full overflow-hidden shrink-0"
            style={{ backgroundColor: "var(--border-subtle)" }}
          >
            <div
              className="h-full transition-all duration-300"
              style={{
                width: `${Math.max(4, props.progressPercent)}%`,
                backgroundColor: "var(--text-primary)",
              }}
            />
          </div>
        )}

        {/* Quiet Top Canvas Toolbar */}
        <div
          className="h-12 shrink-0 px-4 border-b flex items-center justify-between gap-3"
          style={{ borderColor: "var(--border-subtle)" }}
        >
          <div className="flex items-center gap-2 min-w-0">
            <button
              onClick={() => setInspectorOpen((v) => !v)}
              title={inspectorOpen ? "Focus reading mode (Ctrl+I)" : "Show configuration (Ctrl+I)"}
              className="w-7 h-7 rounded-lg flex items-center justify-center transition-colors cursor-pointer"
              style={{ color: "var(--text-secondary)" }}
              onMouseEnter={(e) => (e.currentTarget.style.backgroundColor = "var(--bg-hover)")}
              onMouseLeave={(e) => (e.currentTarget.style.backgroundColor = "transparent")}
            >
              {inspectorOpen ? (
                <PanelLeftClose className="w-4 h-4" strokeWidth={1.7} />
              ) : (
                <PanelLeftOpen className="w-4 h-4" strokeWidth={1.7} />
              )}
            </button>

            {hasNotes && (
              <>
                <div
                  className="flex items-center p-0.5 rounded-lg border"
                  style={{
                    backgroundColor: "var(--bg-subtle)",
                    borderColor: "var(--border-subtle)",
                  }}
                >
                  {(["rendered", "raw"] as const).map((mode) => (
                    <button
                      key={mode}
                      onClick={() => setPreviewMode(mode)}
                      className="h-6 px-2.5 rounded-md text-[11.5px] transition-all cursor-pointer"
                      style={{
                        backgroundColor: previewMode === mode ? "var(--bg-elevated)" : "transparent",
                        color: previewMode === mode ? "var(--text-primary)" : "var(--text-muted)",
                        fontWeight: previewMode === mode ? 550 : 450,
                        boxShadow: previewMode === mode ? "var(--shadow-card)" : "none",
                      }}
                    >
                      {mode === "rendered" ? "Rendered" : "Raw .md"}
                    </button>
                  ))}
                </div>

                {slideOutline.length > 1 && previewMode === "rendered" && (
                  <div className="relative" ref={outlineRef}>
                    <button
                      onClick={() => setOutlineOpen((v) => !v)}
                      title="Jump to slide"
                      className="h-7 px-2.5 rounded-lg border flex items-center gap-1.5 text-[11.5px] font-medium transition-colors cursor-pointer"
                      style={{
                        backgroundColor: outlineOpen ? "var(--bg-hover)" : "var(--bg-subtle)",
                        borderColor: "var(--border-subtle)",
                        color: "var(--text-secondary)",
                      }}
                    >
                      <List className="w-3.5 h-3.5" />
                      <span>Slides</span>
                      <span className="tabular-nums opacity-65">{slideOutline.length}</span>
                    </button>

                    {outlineOpen && (
                      <div
                        className="absolute left-0 top-[calc(100%+6px)] z-30 w-64 max-h-72 overflow-y-auto rounded-xl border p-1.5 space-y-0.5"
                        style={{
                          backgroundColor: "var(--bg-elevated)",
                          borderColor: "var(--border-hairline)",
                          boxShadow: "var(--shadow-popover)",
                        }}
                      >
                        <div
                          className="px-2 py-1 text-[10.5px] font-semibold uppercase tracking-wider"
                          style={{ color: "var(--text-muted)" }}
                        >
                          Jump to slide
                        </div>
                        {slideOutline.map((item) => (
                          <button
                            key={item.num}
                            onClick={() => {
                              document
                                .getElementById(`ls-slide-${item.num}`)
                                ?.scrollIntoView({ behavior: "smooth", block: "start" });
                              setOutlineOpen(false);
                            }}
                            className="w-full text-left px-2 py-1.5 rounded-lg flex items-center gap-2 text-[12px] transition-colors cursor-pointer"
                            style={{ color: "var(--text-primary)" }}
                            onMouseEnter={(e) =>
                              (e.currentTarget.style.backgroundColor = "var(--bg-hover)")
                            }
                            onMouseLeave={(e) =>
                              (e.currentTarget.style.backgroundColor = "transparent")
                            }
                          >
                            <span
                              className="text-[10.5px] font-mono-code tabular-nums shrink-0"
                              style={{ color: "var(--text-muted)" }}
                            >
                              {String(item.num).padStart(2, "0")}
                            </span>
                            <span className="truncate">{item.title}</span>
                          </button>
                        ))}
                      </div>
                    )}
                  </div>
                )}
              </>
            )}
          </div>

          <div className="flex items-center gap-1.5">
            {/* Compact Usage Popover Pill */}
            <div className="relative" ref={statsRef}>
              <button
                onClick={() => setStatsOpen((v) => !v)}
                className="h-7 px-2.5 rounded-lg border flex items-center gap-1.5 text-[11.5px] tabular-nums transition-colors cursor-pointer"
                style={{
                  backgroundColor: "var(--bg-subtle)",
                  borderColor: "var(--border-subtle)",
                  color: "var(--text-secondary)",
                }}
                title="Token usage telemetry"
              >
                <BarChart3 className="w-3 h-3" style={{ color: "var(--text-muted)" }} />
                <span>{formatTokens(props.tokensThisWeek)} / wk</span>
              </button>

              {statsOpen && (
                <div
                  className="absolute right-0 top-[calc(100%+6px)] z-30 w-56 rounded-xl border p-3 space-y-2.5"
                  style={{
                    backgroundColor: "var(--bg-elevated)",
                    borderColor: "var(--border-hairline)",
                    boxShadow: "var(--shadow-popover)",
                  }}
                >
                  <div
                    className="text-[11px] font-semibold uppercase tracking-wider"
                    style={{ color: "var(--text-muted)" }}
                  >
                    Token Telemetry
                  </div>
                  <div className="grid grid-cols-2 gap-2">
                    <div
                      className="rounded-lg p-2 border"
                      style={{
                        backgroundColor: "var(--bg-subtle)",
                        borderColor: "var(--border-subtle)",
                      }}
                    >
                      <div className="text-[10.5px]" style={{ color: "var(--text-muted)" }}>
                        This week
                      </div>
                      <div
                        className="text-[14px] font-semibold tabular-nums mt-0.5"
                        style={{ color: "var(--text-primary)" }}
                      >
                        {formatTokens(props.tokensThisWeek)}
                      </div>
                    </div>
                    <div
                      className="rounded-lg p-2 border"
                      style={{
                        backgroundColor: "var(--bg-subtle)",
                        borderColor: "var(--border-subtle)",
                      }}
                    >
                      <div className="text-[10.5px]" style={{ color: "var(--text-muted)" }}>
                        This month
                      </div>
                      <div
                        className="text-[14px] font-semibold tabular-nums mt-0.5"
                        style={{ color: "var(--text-primary)" }}
                      >
                        {formatTokens(props.tokensThisMonth)}
                      </div>
                    </div>
                  </div>
                  {props.selectedModel && (
                    <div
                      className="flex items-center gap-1.5 text-[11px] pt-1 border-t"
                      style={{
                        borderColor: "var(--border-subtle)",
                        color: "var(--text-secondary)",
                      }}
                    >
                      <Cpu className="w-3 h-3 shrink-0" style={{ color: "var(--text-muted)" }} />
                      <span className="truncate">{props.selectedModel.displayName}</span>
                    </div>
                  )}
                </div>
              )}
            </div>

            {hasNotes && (
              <>
                <button
                  onClick={handleCopyNotes}
                  title="Copy Markdown"
                  className="h-7 px-2.5 rounded-lg border flex items-center gap-1.5 text-[11.5px] font-medium transition-colors cursor-pointer"
                  style={{
                    backgroundColor: "var(--bg-subtle)",
                    borderColor: "var(--border-subtle)",
                    color: copiedNotes ? "var(--accent-success)" : "var(--text-secondary)",
                  }}
                >
                  {copiedNotes ? <Check className="w-3 h-3" /> : <Copy className="w-3 h-3" />}
                  <span>{copiedNotes ? "Copied" : "Copy"}</span>
                </button>

                {props.lastOutputFilePath && (
                  <>
                    <button
                      onClick={() => api.openFile(props.lastOutputFilePath)}
                      title="Open exported file"
                      className="h-7 w-7 rounded-lg border flex items-center justify-center transition-colors cursor-pointer"
                      style={{
                        backgroundColor: "var(--bg-subtle)",
                        borderColor: "var(--border-subtle)",
                        color: "var(--text-secondary)",
                      }}
                    >
                      <ExternalLink className="w-3.5 h-3.5" />
                    </button>
                    <button
                      onClick={() => api.openFolderSelect(props.lastOutputFilePath)}
                      title="Reveal in Explorer"
                      className="h-7 w-7 rounded-lg border flex items-center justify-center transition-colors cursor-pointer"
                      style={{
                        backgroundColor: "var(--bg-subtle)",
                        borderColor: "var(--border-subtle)",
                        color: "var(--text-secondary)",
                      }}
                    >
                      <Folder className="w-3.5 h-3.5" />
                    </button>
                  </>
                )}

                <button
                  onClick={handleToggleChatSmart}
                  className="h-7 px-2.5 rounded-lg border flex items-center gap-1.5 text-[11.5px] font-medium transition-colors cursor-pointer"
                  style={{
                    backgroundColor: props.isChatOpen ? "var(--cta-bg)" : "var(--bg-subtle)",
                    borderColor: props.isChatOpen ? "var(--cta-bg)" : "var(--border-hairline)",
                    color: props.isChatOpen ? "var(--cta-fg)" : "var(--text-primary)",
                  }}
                >
                  <MessageSquare className="w-3 h-3" />
                  <span>{props.isChatOpen ? "Hide Q&A" : "Follow-up Q&A"}</span>
                </button>
              </>
            )}
          </div>
        </div>

        {/* Canvas Main Body (Full Reader OR Split Reader + Q&A) */}
        <div className="flex-1 min-h-0 flex overflow-hidden">
          {/* Notes Reader Pane */}
          <div className="flex-1 min-w-0 h-full overflow-y-auto">
            {!hasNotes ? (
              <div className="h-full flex flex-col items-center justify-center px-8 text-center">
                <div
                  className="w-11 h-11 rounded-2xl border flex items-center justify-center mb-4"
                  style={{
                    backgroundColor: "var(--bg-subtle)",
                    borderColor: "var(--border-hairline)",
                    color: "var(--text-secondary)",
                  }}
                >
                  <Sparkles className="w-5 h-5" strokeWidth={1.6} />
                </div>
                <h2
                  className="text-[16px] font-semibold tracking-tight"
                  style={{ color: "var(--text-primary)" }}
                >
                  Ready to synthesize your lecture
                </h2>
                <p
                  className="text-[13px] mt-1.5 max-w-sm leading-relaxed"
                  style={{ color: "var(--text-muted)" }}
                >
                  Drop a slides PDF in the inspector on the left, optionally attach textbook chapters, and generate clean study notes with LaTeX math.
                </p>
                <div
                  className="mt-5 flex items-center gap-3 text-[11.5px]"
                  style={{ color: "var(--text-faint)" }}
                >
                  <span>Obsidian · HTML · PDF</span>
                  <span>·</span>
                  <span>KaTeX Math</span>
                  <span>·</span>
                  <span>Follow-up Q&amp;A</span>
                </div>
              </div>
            ) : previewMode === "rendered" ? (
              <div className="max-w-[740px] mx-auto px-8 py-8">
                <MarkdownRenderer
                  markdown={props.liveMarkdown}
                  slideImagePaths={props.slideImagePaths}
                />
              </div>
            ) : (
              <div className="max-w-[780px] mx-auto px-8 py-7">
                <pre
                  className="font-mono-code text-[12.5px] leading-[1.7] whitespace-pre-wrap break-words m-0"
                  style={{ color: "var(--text-secondary)" }}
                >
                  {props.liveMarkdown}
                </pre>
              </div>
            )}
          </div>

          {/* Right Split Follow-up Q&A Pane (Resizable Codex side-panel style) */}
          {props.isChatOpen && hasNotes && (
            <>
              <div
                onMouseDown={() => {
                  resizingChatRef.current = true;
                  document.body.style.cursor = "col-resize";
                }}
                title="Drag to resize Q&A pane"
                className="w-1 shrink-0 cursor-col-resize transition-colors hover:bg-[var(--border-strong)]"
                style={{ backgroundColor: "var(--border-hairline)" }}
              />
              <div style={{ width: `${chatWidth}px` }} className="shrink-0 h-full">
                <ChatPanel
                  messages={props.chatMessages}
                  isSending={props.isChatSending}
                  canSend={props.isApiKeyValid && Boolean(props.selectedModel)}
                  subtitle="Full lecture context active"
                  onSend={props.onSendChat}
                />
              </div>
            </>
          )}
        </div>

        {/* Quiet Bottom Status Strip (only visible when status message or generating) */}
        {(props.statusMessage || props.isGenerating) && (
          <div
            className="h-9 shrink-0 px-4 border-t flex items-center justify-between gap-3 text-[11.5px]"
            style={{
              backgroundColor: "var(--bg-shell)",
              borderColor: "var(--border-subtle)",
            }}
          >
            <div className="flex items-center gap-2 min-w-0">
              {props.statusMessage ? (
                <>
                  {props.isStatusError ? (
                    <AlertCircle
                      className="w-3.5 h-3.5 shrink-0"
                      style={{ color: "var(--accent-danger)" }}
                    />
                  ) : (
                    <CheckCircle2
                      className="w-3.5 h-3.5 shrink-0"
                      style={{ color: "var(--accent-success)" }}
                    />
                  )}
                  <span
                    className="truncate"
                    style={{
                      color: props.isStatusError
                        ? "var(--accent-danger)"
                        : "var(--text-secondary)",
                    }}
                  >
                    {props.statusMessage}
                  </span>
                </>
              ) : (
                <span style={{ color: "var(--text-secondary)" }}>{props.progressMessage}</span>
              )}
            </div>

            {hasNotes && (
              <span className="shrink-0 tabular-nums" style={{ color: "var(--text-muted)" }}>
                {props.liveMarkdown.length.toLocaleString()} chars
              </span>
            )}
          </div>
        )}
      </section>
    </div>
  );
}
