import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { api, isTauriRuntime } from "./api";
import type {
  ChatMessageDto,
  GeminiModelInfo,
  HistorySessionDto,
  LectureMode,
  NavTab,
  NoteLanguage,
  OutputFormat,
  SlideProcessingMode,
  SlideThumbnail,
  TokenEstimate,
  UploadedBook,
  UploadedSlides,
} from "./types";
import { Titlebar } from "./components/Titlebar";
import { Sidebar } from "./components/Sidebar";
import { StudioView } from "./components/StudioView";
import { HistoryView } from "./components/HistoryView";
import { SettingsView } from "./components/SettingsView";
import { SkipSlidesModal } from "./components/SkipSlidesModal";

function basename(path: string): string {
  return path.replace(/\\/g, "/").split("/").pop() || path;
}

export default function App() {
  // Navigation & shell
  const [activeTab, setActiveTab] = useState<NavTab>("studio");
  const [sidebarOpen, setSidebarOpen] = useState(true);
  const [isDark, setIsDark] = useState(true);

  // Settings & telemetry
  const [apiKey, setApiKey] = useState("");
  const [savedApiKey, setSavedApiKey] = useState("");
  const [isApiKeyValid, setIsApiKeyValid] = useState(false);
  const [isBusyValidating, setIsBusyValidating] = useState(false);
  const [apiKeyStatus, setApiKeyStatus] = useState("Not configured");
  const [importedFromLegacy, setImportedFromLegacy] = useState(false);
  const [tokensThisWeek, setTokensThisWeek] = useState(0);
  const [tokensThisMonth, setTokensThisMonth] = useState(0);
  const [totalGenerations, setTotalGenerations] = useState(0);

  // Models & Studio config
  const [models, setModels] = useState<GeminiModelInfo[]>([]);
  const [selectedModel, setSelectedModel] = useState<GeminiModelInfo | null>(null);
  const [courses, setCourses] = useState<string[]>([]);
  const [selectedCourse, setSelectedCourse] = useState("");
  const [selectedMode, setSelectedMode] = useState<LectureMode>("MissedLecture");
  const [selectedLanguage, setSelectedLanguage] = useState<NoteLanguage>("Auto");
  const [slideProcessing, setSlideProcessing] = useState<SlideProcessingMode>("TextOnly");
  const [outputFormat, setOutputFormat] = useState<OutputFormat>("Obsidian");
  const [enableThinking, setEnableThinking] = useState(false);
  const [outputPath, setOutputPath] = useState("");
  const [extraNotes, setExtraNotes] = useState("");

  // Materials
  const [slidesFile, setSlidesFile] = useState<UploadedSlides | null>(null);
  const [bookFiles, setBookFiles] = useState<UploadedBook[]>([]);
  const [skippedSlides, setSkippedSlides] = useState<number[]>([]);
  const [dragTarget, setDragTarget] = useState<"slides" | "books" | null>(null);

  // Skip Slides Modal
  const [skipModalOpen, setSkipModalOpen] = useState(false);
  const [skipThumbnails, setSkipThumbnails] = useState<SlideThumbnail[]>([]);
  const [skipLoading, setSkipLoading] = useState(false);

  // Token Estimate
  const [tokenEstimate, setTokenEstimate] = useState<TokenEstimate | null>(null);
  const [isEstimating, setIsEstimating] = useState(false);

  // Generation & Studio Preview
  const [isGenerating, setIsGenerating] = useState(false);
  const [progressPercent, setProgressPercent] = useState(0);
  const [progressMessage, setProgressMessage] = useState("Ready");
  const [statusMessage, setStatusMessage] = useState("");
  const [isStatusError, setIsStatusError] = useState(false);
  const [liveMarkdown, setLiveMarkdown] = useState("");
  const [slideImagePaths, setSlideImagePaths] = useState<string[]>([]);
  const [lastOutputFilePath, setLastOutputFilePath] = useState("");
  const [activeSessionId, setActiveSessionId] = useState<string | null>(null);

  // Studio Follow-up Chat
  const [isChatOpen, setIsChatOpen] = useState(false);
  const [studioChatMessages, setStudioChatMessages] = useState<ChatMessageDto[]>([]);
  const [isStudioChatSending, setIsStudioChatSending] = useState(false);

  // History
  const [sessions, setSessions] = useState<HistorySessionDto[]>([]);
  const [historyStreamingSessionId, setHistoryStreamingSessionId] = useState<string | null>(null);
  const [historyChatOverrides, setHistoryChatOverrides] = useState<
    Record<string, ChatMessageDto[]>
  >({});

  const liveBufferRef = useRef("");
  const activeChatStreamRef = useRef<{ target: "studio" | "history"; streamId: string; sessionId?: string } | null>(null);

  // Apply Dark/Light class to <html> with zero-flash transition suppression
  useEffect(() => {
    const root = document.documentElement;
    root.classList.add("theme-switching");
    root.classList.toggle("dark", isDark);
    void root.offsetHeight;
    const raf = requestAnimationFrame(() => {
      root.classList.remove("theme-switching");
    });
    return () => cancelAnimationFrame(raf);
  }, [isDark]);

  const validateKey = useCallback(
    async (keyToValidate: string, persist: boolean, preferredModelId?: string) => {
      if (!keyToValidate.trim()) {
        setIsApiKeyValid(false);
        setApiKeyStatus("Please enter a Gemini API key");
        setModels([]);
        setSelectedModel(null);
        return;
      }

      setIsBusyValidating(true);
      setApiKeyStatus("Validating key & loading models...");
      try {
        const res = await api.validateAndLoadModels(keyToValidate.trim(), persist);
        setIsApiKeyValid(res.isKeyValid);
        setApiKeyStatus(res.validationMessage);
        setModels(res.models);

        if (res.isKeyValid) {
          if (persist) setSavedApiKey(keyToValidate.trim());
          setSelectedModel((prev) => {
            const targetId = prev?.id || preferredModelId;
            return (
              res.models.find((m) => m.id === targetId) ??
              res.models[0] ??
              null
            );
          });
        } else {
          setSelectedModel(null);
        }
      } catch (err) {
        setIsApiKeyValid(false);
        setApiKeyStatus(`Connection error: ${String(err)}`);
        setModels([]);
        setSelectedModel(null);
      } finally {
        setIsBusyValidating(false);
      }
    },
    []
  );

  const refreshStateAndHistory = useCallback(async () => {
    const [snap, hist] = await Promise.all([api.getInitialState(), api.listHistory()]);
    setTokensThisWeek(snap.tokensThisWeek);
    setTokensThisMonth(snap.tokensThisMonth);
    setTotalGenerations(snap.totalGenerations);
    setCourses(snap.courseHistory);
    setSessions(hist);
    return snap;
  }, []);

  // Initial Bootstrap
  useEffect(() => {
    let mounted = true;
    (async () => {
      const snap = await refreshStateAndHistory();
      if (!mounted) return;

      const dark = !snap.themePreference || snap.themePreference.toLowerCase() === "dark";
      setIsDark(dark);
      setOutputPath(snap.lastOutputPath || "");
      setSelectedCourse(snap.courseHistory[0] || "");
      setImportedFromLegacy(snap.importedFromLegacy);
      setApiKey(snap.apiKey);
      setSavedApiKey(snap.apiKey);

      if (snap.apiKey.trim()) {
        validateKey(snap.apiKey, false, snap.preferredModelId);
      }

      // When inspecting standalone Vite UI preview (non-Tauri), preload a rich lecture preview so every pixel can be inspected
      if (!isTauriRuntime()) {
        setSlidesFile({
          fileName: "Lecture07_Recurrences.pdf",
          filePath: "C:\\Users\\yaser\\Desktop\\Lecture07_Recurrences.pdf",
        });
        setBookFiles([
          {
            fileName: "CLRS_Algorithms_4th.pdf",
            filePath: "C:\\Users\\yaser\\Desktop\\CLRS_Algorithms_4th.pdf",
            chapterInfo: "p94-112",
          },
        ]);
        setLiveMarkdown(api.previewSampleMarkdown);
        setSlideImagePaths(api.previewSampleSlides);
        setLastOutputFilePath("C:\\Users\\yaser\\Documents\\Obsidian\\Algorithms - Notes.md");
        setActiveSessionId("preview-1");
        setStudioChatMessages([
          {
            content:
              "I've reviewed your lecture notes for **Divide & Conquer Recurrences**. Ask me anything about this lecture.",
            isUser: false,
            timestamp: new Date().toISOString(),
          },
        ]);
      }
    })();
    return () => {
      mounted = false;
    };
  }, [refreshStateAndHistory, validateKey]);

  // Tauri Event Listeners
  useEffect(() => {
    const unlisteners: (() => void)[] = [];
    let flushTimer: number | null = null;
    let dirty = false;

    const setup = async () => {
      unlisteners.push(
        await api.listenGenerationProgress((u) => {
          setProgressPercent(Math.min(100, u.percentage));
          setProgressMessage(u.message);
        })
      );

      unlisteners.push(
        await api.listenGenerationChunk((chunk) => {
          liveBufferRef.current += chunk;
          dirty = true;
          if (flushTimer === null) {
            flushTimer = window.setInterval(() => {
              if (dirty) {
                dirty = false;
                setLiveMarkdown(liveBufferRef.current);
              }
            }, 140);
          }
        })
      );

      unlisteners.push(
        await api.listenGenerationReset((md) => {
          liveBufferRef.current = md;
          dirty = false;
          setLiveMarkdown(md);
        })
      );

      unlisteners.push(
        await api.listenSlidesReady((paths) => {
          setSlideImagePaths(paths);
        })
      );

      unlisteners.push(
        await api.listenChatChunk(({ streamId, chunk }) => {
          const active = activeChatStreamRef.current;
          if (!active || active.streamId !== streamId) return;

          if (active.target === "studio") {
            setStudioChatMessages((prev) => {
              if (prev.length === 0) return prev;
              const copy = [...prev];
              const last = copy[copy.length - 1];
              if (!last.isUser) {
                copy[copy.length - 1] = {
                  ...last,
                  content: last.content === "…" ? chunk : last.content + chunk,
                };
              }
              return copy;
            });
          } else if (active.sessionId) {
            const sid = active.sessionId;
            setHistoryChatOverrides((prev) => {
              const list = prev[sid];
              if (!list || list.length === 0) return prev;
              const copy = [...list];
              const last = copy[copy.length - 1];
              if (!last.isUser) {
                copy[copy.length - 1] = {
                  ...last,
                  content: last.content === "…" ? chunk : last.content + chunk,
                };
              }
              return { ...prev, [sid]: copy };
            });
          }
        })
      );

      unlisteners.push(
        await api.listenDragDrop((ev) => {
          if (ev.type === "leave") {
            setDragTarget(null);
            return;
          }
          const booksEl = document.getElementById("books-dropzone");
          const overBooks = booksEl
            ? (() => {
                const r = booksEl.getBoundingClientRect();
                return ev.x >= r.left && ev.x <= r.right && ev.y >= r.top && ev.y <= r.bottom;
              })()
            : false;

          if (ev.type === "over") {
            setDragTarget(overBooks ? "books" : "slides");
          } else if (ev.type === "drop") {
            setDragTarget(null);
            const pdfs = ev.paths.filter((p) => p.toLowerCase().endsWith(".pdf"));
            if (pdfs.length === 0) {
              setStatusMessage("Only PDF files are supported.");
              setIsStatusError(true);
              return;
            }
            setStatusMessage("");
            setIsStatusError(false);
            if (overBooks) {
              setBookFiles((prev) => [
                ...prev,
                ...pdfs.map((p) => ({ fileName: basename(p), filePath: p, chapterInfo: "" })),
              ]);
            } else {
              const first = pdfs[0];
              setSlidesFile({ fileName: basename(first), filePath: first });
              setSkippedSlides([]);
            }
          }
        })
      );
    };

    setup();
    return () => {
      if (flushTimer !== null) window.clearInterval(flushTimer);
      unlisteners.forEach((fn) => fn());
    };
  }, []);

  // Automatic token estimation whenever slides / books / slideProcessing change
  useEffect(() => {
    if (!slidesFile) {
      setTokenEstimate(null);
      setIsEstimating(false);
      return;
    }
    let cancelled = false;
    setIsEstimating(true);
    const timer = window.setTimeout(async () => {
      try {
        const est = await api.estimateTokens(slidesFile.filePath, bookFiles, slideProcessing);
        if (!cancelled) setTokenEstimate(est);
      } catch {
        if (!cancelled) setTokenEstimate(null);
      } finally {
        if (!cancelled) setIsEstimating(false);
      }
    }, 220);

    return () => {
      cancelled = true;
      window.clearTimeout(timer);
    };
  }, [slidesFile, bookFiles, slideProcessing]);

  // Global keyboard shortcuts
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.ctrlKey || e.metaKey) {
        if (e.key === "1") {
          e.preventDefault();
          setActiveTab("studio");
        } else if (e.key === "2") {
          e.preventDefault();
          setActiveTab("history");
        } else if (e.key === "3") {
          e.preventDefault();
          setActiveTab("settings");
        } else if (e.key.toLowerCase() === "b") {
          e.preventDefault();
          setSidebarOpen((v) => !v);
        } else if (e.key.toLowerCase() === "n") {
          e.preventDefault();
          handleNewLecture();
        }
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);

  const canGenerate =
    Boolean(slidesFile) &&
    isApiKeyValid &&
    !isGenerating &&
    Boolean(selectedModel?.id) &&
    outputPath.trim().length > 0;

  const blockedReason = useMemo(() => {
    if (isGenerating) return "Generating lecture notes...";
    if (!isApiKeyValid) return "Configure a valid Gemini API key in Settings";
    if (!selectedModel?.id) return "Waiting for available text models";
    if (!slidesFile) return "Upload a lecture slides PDF";
    if (!outputPath.trim()) return "Choose a save folder";
    return "";
  }, [isGenerating, isApiKeyValid, selectedModel, slidesFile, outputPath]);

  const handleToggleTheme = async () => {
    const next: "Dark" | "Light" = isDark ? "Light" : "Dark";
    setIsDark(next === "Dark");
    await api.setTheme(next);
  };

  const handleSetTheme = async (theme: "Dark" | "Light") => {
    setIsDark(theme === "Dark");
    await api.setTheme(theme);
  };

  const handleSelectModel = async (m: GeminiModelInfo) => {
    setSelectedModel(m);
    if (isStatusError) {
      setStatusMessage("");
      setIsStatusError(false);
    }
    await api.setPreferredModel(m.id);
  };

  const handleNewLecture = () => {
    setActiveTab("studio");
    setSlidesFile(null);
    setBookFiles([]);
    setSkippedSlides([]);
    setLiveMarkdown("");
    liveBufferRef.current = "";
    setSlideImagePaths([]);
    setLastOutputFilePath("");
    setActiveSessionId(null);
    setIsChatOpen(false);
    setStudioChatMessages([]);
    setStatusMessage("");
    setIsStatusError(false);
  };

  const handlePickSlides = async () => {
    const path = await api.pickSlidesPdf();
    if (path) {
      setSlidesFile({ fileName: basename(path), filePath: path });
      setSkippedSlides([]);
      setStatusMessage("");
      setIsStatusError(false);
    }
  };

  const handlePickBooks = async () => {
    const paths = await api.pickBookPdfs();
    if (paths.length > 0) {
      setBookFiles((prev) => [
        ...prev,
        ...paths.map((p) => ({ fileName: basename(p), filePath: p, chapterInfo: "" })),
      ]);
    }
  };

  const handleOpenSkipSlides = async () => {
    if (!slidesFile) return;
    setSkipModalOpen(true);
    setSkipLoading(true);
    try {
      const thumbs = await api.getSlideThumbnails(slidesFile.filePath);
      setSkipThumbnails(thumbs);
    } catch (e) {
      setSkipModalOpen(false);
      setStatusMessage(`Failed to load slide previews: ${String(e)}`);
      setIsStatusError(true);
    } finally {
      setSkipLoading(false);
    }
  };

  const handleGenerate = async () => {
    if (!canGenerate || !slidesFile || !selectedModel) return;

    setIsGenerating(true);
    setProgressPercent(2);
    setProgressMessage("Starting...");
    setStatusMessage("");
    setIsStatusError(false);
    setLiveMarkdown("");
    liveBufferRef.current = "";
    setSlideImagePaths([]);
    setLastOutputFilePath("");
    setIsChatOpen(false);
    setStudioChatMessages([]);

    try {
      const res = await api.startGeneration({
        courseName: selectedCourse.trim(),
        format: outputFormat,
        mode: selectedMode,
        language: selectedLanguage,
        extraNotes,
        outputPath: outputPath.trim(),
        selectedModelId: selectedModel.id,
        enableThinking,
        outputTokenLimit: selectedModel.outputTokenLimit,
        supportsThinking: selectedModel.supportsThinking,
        slideProcessing,
        slidesPath: slidesFile.filePath,
        slidesFileName: slidesFile.fileName,
        bookFiles,
        skippedSlides,
      });

      liveBufferRef.current = res.markdownContent;
      setLiveMarkdown(res.markdownContent);
      setSlideImagePaths(res.slideImagePaths);
      setLastOutputFilePath(res.outputFilePath);
      setActiveSessionId(res.sessionId);
      setProgressPercent(100);
      setProgressMessage("Ready");
      setStatusMessage(`Notes saved to ${res.outputFilePath}`);
      setIsStatusError(false);
      setStudioChatMessages([
        {
          content: "I've reviewed your lecture notes. Ask me anything about this material.",
          isUser: false,
          timestamp: new Date().toISOString(),
        },
      ]);

      await refreshStateAndHistory();
    } catch (err) {
      const msg = String(err);
      setStatusMessage(msg);
      setIsStatusError(true);
      setProgressMessage(msg.toLowerCase().includes("cancelled") ? "Cancelled" : "Error");
    } finally {
      setIsGenerating(false);
    }
  };

  const handleSendStudioChat = async (text: string) => {
    if (!selectedModel || isStudioChatSending || !liveMarkdown.trim()) return;
    const streamId = `studio-${Date.now()}`;
    const historyBefore = [...studioChatMessages];

    setIsStudioChatSending(true);
    activeChatStreamRef.current = { target: "studio", streamId };

    setStudioChatMessages((prev) => [
      ...prev,
      { content: text, isUser: true, timestamp: new Date().toISOString() },
      { content: "…", isUser: false, timestamp: new Date().toISOString() },
    ]);

    try {
      const fullReply = await api.sendChatMessage({
        streamId,
        sessionId: activeSessionId,
        modelId: selectedModel.id,
        thinkingEnabled: enableThinking,
        outputTokenLimit: selectedModel.outputTokenLimit,
        supportsThinking: selectedModel.supportsThinking,
        lectureMarkdown: liveMarkdown,
        history: historyBefore,
        message: text,
      });

      setStudioChatMessages((prev) => {
        const copy = [...prev];
        if (copy.length > 0 && !copy[copy.length - 1].isUser) {
          copy[copy.length - 1] = {
            content: fullReply,
            isUser: false,
            timestamp: new Date().toISOString(),
          };
        }
        return copy;
      });
      await refreshStateAndHistory();
    } catch (err) {
      setStudioChatMessages((prev) => {
        const copy = prev.slice(0, -1);
        copy.push({
          content: `Error: ${String(err)}`,
          isUser: false,
          timestamp: new Date().toISOString(),
        });
        return copy;
      });
    } finally {
      activeChatStreamRef.current = null;
      setIsStudioChatSending(false);
    }
  };

  const handleSendHistoryChat = async (session: HistorySessionDto, text: string) => {
    if (!selectedModel || historyStreamingSessionId) return;
    const streamId = `history-${session.id}-${Date.now()}`;
    const existing = historyChatOverrides[session.id] ?? session.chatHistory;

    setHistoryStreamingSessionId(session.id);
    activeChatStreamRef.current = { target: "history", streamId, sessionId: session.id };

    setHistoryChatOverrides((prev) => ({
      ...prev,
      [session.id]: [
        ...existing,
        { content: text, isUser: true, timestamp: new Date().toISOString() },
        { content: "…", isUser: false, timestamp: new Date().toISOString() },
      ],
    }));

    try {
      const reply = await api.sendChatMessage({
        streamId,
        sessionId: session.id,
        modelId: selectedModel.id,
        thinkingEnabled: enableThinking,
        outputTokenLimit: selectedModel.outputTokenLimit,
        supportsThinking: selectedModel.supportsThinking,
        lectureMarkdown: session.markdownContent,
        history: existing,
        message: text,
      });

      setHistoryChatOverrides((prev) => {
        const list = prev[session.id] ? [...prev[session.id]] : [...existing];
        if (list.length > 0 && !list[list.length - 1].isUser) {
          list[list.length - 1] = {
            content: reply,
            isUser: false,
            timestamp: new Date().toISOString(),
          };
        }
        return { ...prev, [session.id]: list };
      });
      await refreshStateAndHistory();
    } catch (err) {
      setHistoryChatOverrides((prev) => {
        const list = (prev[session.id] ?? existing).slice(0, -1);
        list.push({
          content: `Error: ${String(err)}`,
          isUser: false,
          timestamp: new Date().toISOString(),
        });
        return { ...prev, [session.id]: list };
      });
    } finally {
      activeChatStreamRef.current = null;
      setHistoryStreamingSessionId(null);
    }
  };

  const handleResumeSession = async (session: HistorySessionDto) => {
    setActiveTab("studio");
    setLiveMarkdown(session.markdownContent);
    liveBufferRef.current = session.markdownContent;
    setLastOutputFilePath(session.outputFilePath);
    setActiveSessionId(session.id);
    if (session.courseName) setSelectedCourse(session.courseName);

    const imgs = await api.resolveSlideImagesForOutput(session.outputFilePath);
    setSlideImagePaths(imgs);

    const chat =
      session.chatHistory.length > 0
        ? session.chatHistory
        : [
            {
              content: `I've reviewed your lecture notes for **${session.lectureTitle || session.slidesFileName}**. Ask me anything about this lecture.`,
              isUser: false,
              timestamp: session.timestamp,
            },
          ];
    setStudioChatMessages(chat);
    setIsChatOpen(true);
  };

  const handleDeleteSession = async (sessionId: string) => {
    const updated = await api.deleteHistorySession(sessionId);
    setSessions(updated);
  };

  const handleRemoveCourse = async (course: string) => {
    const snap = await api.removeCourse(course);
    setCourses(snap.courseHistory);
    if (selectedCourse === course) {
      setSelectedCourse(snap.courseHistory[0] || "");
    }
  };

  const handleApiKeyChange = (val: string) => {
    setApiKey(val);
    if (val.trim() !== savedApiKey && isApiKeyValid) {
      setIsApiKeyValid(false);
      setApiKeyStatus("Unsaved changes — click Save & Validate");
    }
  };

  const handleResetComplete = async () => {
    setApiKey("");
    setSavedApiKey("");
    setIsApiKeyValid(false);
    setApiKeyStatus("Not configured");
    setModels([]);
    setSelectedModel(null);
    setOutputPath("");
    setSelectedCourse("");
    setImportedFromLegacy(false);
    handleNewLecture();
    await refreshStateAndHistory();
  };

  return (
    <div
      className="h-screen w-screen flex flex-col overflow-hidden"
      style={{ backgroundColor: "var(--bg-shell)" }}
    >
      <Titlebar
        activeTab={activeTab}
        sidebarOpen={sidebarOpen}
        onToggleSidebar={() => setSidebarOpen((v) => !v)}
        isGenerating={isGenerating}
        progressMessage={progressMessage}
      />

      <div className="flex-1 min-h-0 flex overflow-hidden">
        <Sidebar
          open={sidebarOpen}
          activeTab={activeTab}
          onSelectTab={setActiveTab}
          sessions={sessions}
          activeSessionId={activeSessionId}
          onQuickOpenSession={handleResumeSession}
          onNewLecture={handleNewLecture}
          isApiKeyValid={isApiKeyValid}
          apiStatusLabel={apiKeyStatus}
          isDark={isDark}
          onToggleTheme={handleToggleTheme}
        />

        <main className="flex-1 min-w-0 h-full flex overflow-hidden">
          {activeTab === "studio" && (
            <StudioView
              courses={courses}
              selectedCourse={selectedCourse}
              onChangeCourse={setSelectedCourse}
              onRemoveCourse={handleRemoveCourse}
              selectedMode={selectedMode}
              onChangeMode={setSelectedMode}
              selectedLanguage={selectedLanguage}
              onChangeLanguage={setSelectedLanguage}
              models={models}
              selectedModel={selectedModel}
              onSelectModel={handleSelectModel}
              slideProcessing={slideProcessing}
              onChangeSlideProcessing={setSlideProcessing}
              outputFormat={outputFormat}
              onChangeOutputFormat={setOutputFormat}
              enableThinking={enableThinking}
              onToggleThinking={setEnableThinking}
              outputPath={outputPath}
              onChangeOutputPath={(p) => {
                setOutputPath(p);
                api.setLastOutputPath(p);
              }}
              extraNotes={extraNotes}
              onChangeExtraNotes={setExtraNotes}
              slidesFile={slidesFile}
              onPickSlides={handlePickSlides}
              onRemoveSlides={() => {
                setSlidesFile(null);
                setSkippedSlides([]);
              }}
              bookFiles={bookFiles}
              onPickBooks={handlePickBooks}
              onRemoveBook={(idx) =>
                setBookFiles((prev) => prev.filter((_, i) => i !== idx))
              }
              onUpdateBookChapter={(idx, chapter) =>
                setBookFiles((prev) =>
                  prev.map((b, i) => (i === idx ? { ...b, chapterInfo: chapter } : b))
                )
              }
              skippedSlides={skippedSlides}
              onOpenSkipSlides={handleOpenSkipSlides}
              dragTarget={dragTarget}
              isApiKeyValid={isApiKeyValid}
              isGenerating={isGenerating}
              canGenerate={canGenerate}
              blockedReason={blockedReason}
              progressPercent={progressPercent}
              progressMessage={progressMessage}
              statusMessage={statusMessage}
              isStatusError={isStatusError}
              tokenEstimate={tokenEstimate}
              isEstimating={isEstimating}
              liveMarkdown={liveMarkdown}
              slideImagePaths={slideImagePaths}
              lastOutputFilePath={lastOutputFilePath}
              tokensThisWeek={tokensThisWeek}
              tokensThisMonth={tokensThisMonth}
              onGenerate={handleGenerate}
              onCancelGeneration={() => api.cancelGeneration()}
              isChatOpen={isChatOpen}
              onToggleChat={() => setIsChatOpen((v) => !v)}
              chatMessages={studioChatMessages}
              isChatSending={isStudioChatSending}
              onSendChat={handleSendStudioChat}
            />
          )}

          {activeTab === "history" && (
            <HistoryView
              sessions={sessions}
              isApiKeyValid={isApiKeyValid}
              hasActiveModel={Boolean(selectedModel?.id)}
              onDeleteSession={handleDeleteSession}
              onResumeInStudio={handleResumeSession}
              onSendHistoryChat={handleSendHistoryChat}
              streamingSessionId={historyStreamingSessionId}
              streamingMessages={historyChatOverrides}
            />
          )}

          {activeTab === "settings" && (
            <SettingsView
              apiKey={apiKey}
              onChangeApiKey={handleApiKeyChange}
              isApiKeyValid={isApiKeyValid}
              isBusyValidating={isBusyValidating}
              apiKeyStatus={apiKeyStatus}
              onSaveAndValidate={() => validateKey(apiKey, true)}
              isDark={isDark}
              onSetTheme={handleSetTheme}
              tokensThisWeek={tokensThisWeek}
              tokensThisMonth={tokensThisMonth}
              totalGenerations={totalGenerations}
              importedFromLegacy={importedFromLegacy}
              isGenerating={isGenerating}
              onResetComplete={handleResetComplete}
            />
          )}
        </main>
      </div>

      <SkipSlidesModal
        isOpen={skipModalOpen}
        isLoading={skipLoading}
        thumbnails={skipThumbnails}
        skippedSlides={skippedSlides}
        onToggleSlide={(num) =>
          setSkippedSlides((prev) =>
            prev.includes(num) ? prev.filter((n) => n !== num) : [...prev, num]
          )
        }
        onClearAll={() => setSkippedSlides([])}
        onClose={() => setSkipModalOpen(false)}
      />
    </div>
  );
}
