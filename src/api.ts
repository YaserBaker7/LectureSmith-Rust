import { invoke, convertFileSrc } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { open as dialogOpen } from "@tauri-apps/plugin-dialog";
import { getCurrentWindow } from "@tauri-apps/api/window";
import type {
  AppStateSnapshot,
  CacheCleanupResult,
  ChatSendRequest,
  GeminiModelInfo,
  GenerationRequest,
  GenerationResult,
  HistorySessionDto,
  ModelValidationResult,
  ProgressUpdate,
  SlideProcessingMode,
  SlideThumbnail,
  TokenEstimate,
  UploadedBook,
} from "./types";

export function isTauriRuntime(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

export function resolveImageSrc(filePath: string): string {
  if (!filePath) return "";
  if (filePath.startsWith("data:") || filePath.startsWith("http://") || filePath.startsWith("https://")) {
    return filePath;
  }
  if (isTauriRuntime()) {
    return convertFileSrc(filePath);
  }
  return filePath;
}

// ── Preview-only realistic sample fixtures (only used when inspecting UI in standalone Vite browser) ──
function escapeXml(s: string): string {
  return s
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;")
    .replace(/"/g, "&quot;");
}

function makeSvgSlide(num: number, title: string, subtitle: string): string {
  const safeTitle = escapeXml(title);
  const safeSubtitle = escapeXml(subtitle);
  const svg = `<svg xmlns="http://www.w3.org/2000/svg" width="960" height="540" viewBox="0 0 960 540">
    <rect width="960" height="540" fill="#141418"/>
    <rect x="28" y="28" width="904" height="484" rx="14" fill="#1b1b21" stroke="#2c2c35" stroke-width="2"/>
    <text x="64" y="92" fill="#71717a" font-family="Inter,Segoe UI,sans-serif" font-size="18" font-weight="600">CS 240 · LECTURE 07 · SLIDE ${String(num).padStart(2, "0")}</text>
    <text x="64" y="160" fill="#f4f4f6" font-family="Inter,Segoe UI,sans-serif" font-size="38" font-weight="700">${safeTitle}</text>
    <text x="64" y="212" fill="#a1a1aa" font-family="Inter,Segoe UI,sans-serif" font-size="22">${safeSubtitle}</text>
    <rect x="64" y="264" width="380" height="176" rx="12" fill="#121216" stroke="#2c2c35"/>
    <rect x="476" y="264" width="420" height="176" rx="12" fill="#121216" stroke="#2c2c35"/>
    <text x="92" y="318" fill="#e4e4e7" font-family="Consolas,monospace" font-size="20">T(n) = 2T(n/2) + Θ(n)</text>
    <text x="92" y="362" fill="#a1a1aa" font-family="Inter,sans-serif" font-size="18">Master Theorem · Case 2</text>
    <text x="92" y="398" fill="#34d399" font-family="Consolas,monospace" font-size="19">⇒ T(n) = Θ(n log n)</text>
    <circle cx="585" cy="352" r="44" fill="none" stroke="#38bdf8" stroke-width="3"/>
    <circle cx="715" cy="352" r="44" fill="none" stroke="#a1a1aa" stroke-width="2.5"/>
    <line x1="629" y1="352" x2="671" y2="352" stroke="#71717a" stroke-width="2.5"/>
    <text x="568" y="359" fill="#e4e4e7" font-family="Consolas,monospace" font-size="18">L</text>
    <text x="706" y="359" fill="#e4e4e7" font-family="Consolas,monospace" font-size="18">R</text>
  </svg>`;
  return `data:image/svg+xml;charset=utf-8,${encodeURIComponent(svg)}`;
}

const PREVIEW_SLIDES = [
  makeSvgSlide(1, "Divide & Conquer Recurrences", "Asymptotic Bounds & The Master Theorem"),
  makeSvgSlide(2, "Recursion Tree Analysis", "Visualizing Work Per Level Across log₂(n) Depth"),
  makeSvgSlide(3, "Merge Sort & Matrix Multiplication", "Strassen's Sub-Cubic Recurrence Bound"),
  makeSvgSlide(4, "Amortized Potential Method", "Dynamic Tables & Aggregate Analysis"),
  makeSvgSlide(5, "Exam Pitfalls & Edge Cases", "Polynomial Separation Conditions"),
  makeSvgSlide(6, "Summary & Practice Problems", "CLRS Chapter 4 Exercises"),
];

const PREVIEW_MARKDOWN = `# Divide & Conquer Recurrences

A comprehensive lecture synthesis covering recursion trees, the **Master Theorem**, and tight asymptotic bounds for divide-and-conquer algorithms.

## Slide 1 — Divide & Conquer Recurrences

![[slides/slide_01.png]]

Divide-and-conquer algorithms solve a problem of size $n$ by breaking it into $a$ subproblems of size $n/b$, solving them recursively, and combining results in $f(n)$ time:

$$T(n) = a\\,T\\!\\left(\\frac{n}{b}\\right) + f(n)$$

> [!important] Core Intuition
> Every divide-and-conquer recurrence is a tug-of-war between the **number of leaves** $n^{\\log_b a}$ (recursive branching) and the **root cost** $f(n)$ (work spent dividing and combining). Whichever term dominates asymptotically determines $T(n)$.

- **Branching factor ($a \\ge 1$):** Number of recursive subcalls spawned per node.
- **Shrinkage factor ($b > 1$):** Factor by which input size decreases each level, yielding tree height $h = \\log_b n$.
- **Combine work ($f(n)$):** Non-recursive overhead at the root call.

## Slide 2 — Recursion Tree & Master Theorem

![[slides/slide_02.png]]

Summing the work across all $\\log_b n$ levels gives three classic regimes comparing $f(n)$ against the watershed function $n^{\\log_b a}$:

\`\`\`rust
fn merge_sort<T: Ord + Clone>(arr: &mut [T]) {
    let n = arr.len();
    if n <= 1 {
        return;
    }
    let mid = n / 2;
    merge_sort(&mut arr[..mid]);
    merge_sort(&mut arr[mid..]);
    merge_in_place(arr, mid); // Θ(n) combine step
}
\`\`\`

> [!tip] Exam Shortcut
> For Merge Sort, $a = 2$, $b = 2$, so $n^{\\log_2 2} = n^1$. Since $f(n) = \\Theta(n)$ matches the watershed exactly, **Case 2** applies immediately and yields $T(n) = \\Theta(n \\log n)$.

> [!warning] Watch Out for Polynomial Gaps
> Cases 1 and 3 require a **polynomial** separation ($n^{\\log_b a \\pm \\varepsilon}$), not merely a logarithmic factor. For example, $T(n) = 2T(n/2) + n/\\log n$ falls into the gap between cases and must be solved via a recursion tree.

## Key Concepts Summary

| Concept | Description |
|---|---|
| Watershed Function | $n^{\\log_b a}$, representing total leaf work at the bottom of the recursion tree. |
| Case 1 (Leaf-Heavy) | $f(n) = O(n^{\\log_b a - \\varepsilon}) \\implies T(n) = \\Theta(n^{\\log_b a})$. |
| Case 2 (Balanced) | $f(n) = \\Theta(n^{\\log_b a} \\log^k n) \\implies T(n) = \\Theta(n^{\\log_b a} \\log^{k+1} n)$. |
| Case 3 (Root-Heavy) | $f(n) = \\Omega(n^{\\log_b a + \\varepsilon})$ + regularity $\\implies T(n) = \\Theta(f(n))$. |
`;

const PREVIEW_MODELS: GeminiModelInfo[] = [
  {
    id: "gemini-4-hydrogen",
    displayName: "Gemini 4 Hydrogen",
    isFree: true,
    outputTokenLimit: 65536,
    inputTokenLimit: 1048576,
    supportsThinking: true,
    isDeprecated: false,
    pricingSummary: "Free Tier  •  Paid $1.50/$7.50 per 1M",
  },
  {
    id: "gemini-3.8-flash",
    displayName: "Gemini 3.8 Flash",
    isFree: true,
    outputTokenLimit: 65536,
    inputTokenLimit: 1048576,
    supportsThinking: true,
    isDeprecated: false,
    pricingSummary: "Free Tier  •  Paid $0.75/$3.75 per 1M",
  },
  {
    id: "gemini-4-carbon",
    displayName: "Gemini 4 Carbon",
    isFree: false,
    outputTokenLimit: 65536,
    inputTokenLimit: 1048576,
    supportsThinking: true,
    isDeprecated: false,
    pricingSummary: "Paid Only  •  $2.00/$10.00 per 1M",
  },
];

let previewTheme: "Dark" | "Light" = "Dark";
let previewCourses = ["Algorithms & Data Structures", "Operating Systems", "Linear Algebra"];
let previewHistory: HistorySessionDto[] = [
  {
    id: "preview-1",
    timestamp: new Date(Date.now() - 2 * 3600 * 1000).toISOString(),
    courseName: "Algorithms & Data Structures",
    lectureTitle: "Divide & Conquer Recurrences",
    slidesFileName: "Lecture07_Recurrences.pdf",
    outputFilePath: "C:\\Users\\yaser\\Documents\\Obsidian\\Algorithms - Notes.md",
    fileExists: true,
    format: "Obsidian",
    mode: "MissedLecture",
    markdownContent: PREVIEW_MARKDOWN,
    chatHistory: [
      {
        content: "Why does Case 3 of the Master Theorem need the regularity condition?",
        isUser: true,
        timestamp: new Date(Date.now() - 1800 * 1000).toISOString(),
      },
      {
        content:
          "The **regularity condition** $a\\,f(n/b) \\le c\\,f(n)$ for some $c < 1$ ensures that the cost per level decreases geometrically as you descend the recursion tree.\n\nWithout it, an oscillating function like $f(n) = n^2(2 - \\cos n)$ could satisfy $f(n) = \\Omega(n^{\\log_b a + \\varepsilon})$ while still blowing up at deeper levels, breaking the root-dominance guarantee.",
        isUser: false,
        timestamp: new Date(Date.now() - 1750 * 1000).toISOString(),
      },
    ],
  },
  {
    id: "preview-2",
    timestamp: new Date(Date.now() - 3 * 86400 * 1000).toISOString(),
    courseName: "Operating Systems",
    lectureTitle: "Virtual Memory & Page Replacement",
    slidesFileName: "OS_L09_Paging.pdf",
    outputFilePath: "C:\\Users\\yaser\\Documents\\Notes\\Operating Systems - Notes.pdf",
    fileExists: true,
    format: "PDF",
    mode: "AttendedLecture",
    markdownContent:
      "# Virtual Memory & Page Replacement\n\n## Slide 1 — Multi-Level Page Tables\n\nHierarchical page tables reduce contiguous memory overhead by allocating inner page-table pages on demand.\n\n$$\\text{Effective Access Time} = (1 - p)\\cdot t_{\\text{mem}} + p \\cdot t_{\\text{fault}}$$\n\n## Key Concepts Summary\n\n| Concept | Description |\n|---|---|\n| TLB | Translation Lookaside Buffer caching virtual-to-physical frame mappings. |\n| Belady's Anomaly | Increasing page frames can paradoxically increase faults under FIFO. |",
    chatHistory: [],
  },
  {
    id: "preview-3",
    timestamp: new Date(Date.now() - 8 * 86400 * 1000).toISOString(),
    courseName: "Linear Algebra",
    lectureTitle: "Eigenvalues & Spectral Decomposition",
    slidesFileName: "LA_Week06_Spectral.pdf",
    outputFilePath: "C:\\Users\\yaser\\Documents\\Notes\\Linear Algebra - Notes.html",
    fileExists: false,
    format: "HTML",
    mode: "MissedLecture",
    markdownContent:
      "# Eigenvalues & Spectral Decomposition\n\n## Slide 1 — Characteristic Polynomial\n\nFor a square matrix $A \\in \\mathbb{R}^{n \\times n}$, scalars $\\lambda$ satisfy $\\det(A - \\lambda I) = 0$.",
    chatHistory: [],
  },
];

export const api = {
  async getInitialState(): Promise<AppStateSnapshot> {
    if (!isTauriRuntime()) {
      return {
        hasApiKey: true,
        apiKey: "AIzaSyPreviewDemoKeyOnly1234567890",
        lastOutputPath: "C:\\Users\\yaser\\Documents\\Obsidian\\University",
        preferredModelId: "gemini-4-hydrogen",
        themePreference: previewTheme,
        courseHistory: [...previewCourses],
        tokensThisWeek: 48200,
        tokensThisMonth: 194500,
        totalGenerations: 14,
        importedFromLegacy: true,
      };
    }
    return invoke<AppStateSnapshot>("get_initial_state");
  },

  async validateAndLoadModels(apiKey: string, persist: boolean): Promise<ModelValidationResult> {
    if (!isTauriRuntime()) {
      return {
        isKeyValid: apiKey.trim().length > 5,
        validationMessage:
          apiKey.trim().length > 5 ? "Connected (3 text models)" : "Invalid API key.",
        models: apiKey.trim().length > 5 ? PREVIEW_MODELS : [],
      };
    }
    return invoke<ModelValidationResult>("validate_and_load_models", { apiKey, persist });
  },

  async setTheme(theme: "Dark" | "Light"): Promise<AppStateSnapshot> {
    if (!isTauriRuntime()) {
      previewTheme = theme;
      return this.getInitialState();
    }
    return invoke<AppStateSnapshot>("set_theme", { theme });
  },

  async setPreferredModel(modelId: string): Promise<void> {
    if (!isTauriRuntime()) return;
    return invoke("set_preferred_model", { modelId });
  },

  async setLastOutputPath(path: string): Promise<void> {
    if (!isTauriRuntime()) return;
    return invoke("set_last_output_path", { path });
  },

  async removeCourse(course: string): Promise<AppStateSnapshot> {
    if (!isTauriRuntime()) {
      previewCourses = previewCourses.filter((c) => c !== course);
      return this.getInitialState();
    }
    return invoke<AppStateSnapshot>("remove_course", { course });
  },

  async estimateTokens(
    slidesPath: string,
    books: UploadedBook[],
    slideProcessing: SlideProcessingMode
  ): Promise<TokenEstimate> {
    if (!isTauriRuntime()) {
      return {
        estimatedTokens: slideProcessing === "VisionAI" ? 18400 : 12400,
        slideCount: 6,
        includesVision: slideProcessing === "VisionAI",
      };
    }
    return invoke<TokenEstimate>("estimate_tokens", { slidesPath, books, slideProcessing });
  },

  async getSlideThumbnails(slidesPath: string): Promise<SlideThumbnail[]> {
    if (!isTauriRuntime()) {
      return PREVIEW_SLIDES.map((src, i) => ({ slideNumber: i + 1, imagePath: src }));
    }
    return invoke<SlideThumbnail[]>("get_slide_thumbnails", { slidesPath });
  },

  async startGeneration(req: GenerationRequest): Promise<GenerationResult> {
    if (!isTauriRuntime()) {
      return {
        markdownContent: PREVIEW_MARKDOWN,
        slideImagePaths: PREVIEW_SLIDES,
        inputTokens: 12400,
        outputTokens: 3200,
        outputFilePath: "C:\\Users\\yaser\\Documents\\Obsidian\\Algorithms - Notes.md",
        sessionId: "preview-1",
      };
    }
    return invoke<GenerationResult>("start_generation", { req });
  },

  async cancelGeneration(): Promise<void> {
    if (!isTauriRuntime()) return;
    return invoke("cancel_generation");
  },

  async listHistory(): Promise<HistorySessionDto[]> {
    if (!isTauriRuntime()) {
      return [...previewHistory];
    }
    return invoke<HistorySessionDto[]>("list_history");
  },

  async deleteHistorySession(sessionId: string): Promise<HistorySessionDto[]> {
    if (!isTauriRuntime()) {
      previewHistory = previewHistory.filter((s) => s.id !== sessionId);
      return [...previewHistory];
    }
    return invoke<HistorySessionDto[]>("delete_history_session", { sessionId });
  },

  async resolveSlideImagesForOutput(outputFilePath: string): Promise<string[]> {
    if (!isTauriRuntime()) {
      return PREVIEW_SLIDES;
    }
    return invoke<string[]>("resolve_slide_images_for_output", { outputFilePath });
  },

  async sendChatMessage(req: ChatSendRequest): Promise<string> {
    if (!isTauriRuntime()) {
      return "That's a great question! From **Slide 2**, notice that the work at depth $i$ is $a^i f(n/b^i)$. Summing from $i = 0$ to $\\log_b n - 1$ immediately shows whether the geometric series is increasing (Case 1), constant (Case 2), or decreasing (Case 3).";
    }
    return invoke<string>("send_chat_message", { req });
  },

  async copyToClipboard(text: string): Promise<void> {
    if (!isTauriRuntime()) {
      await navigator.clipboard?.writeText(text).catch(() => {});
      return;
    }
    return invoke("copy_to_clipboard", { text });
  },

  async openFile(path: string): Promise<void> {
    if (!isTauriRuntime()) return;
    return invoke("open_file", { path });
  },

  async openFolderSelect(path: string): Promise<void> {
    if (!isTauriRuntime()) return;
    return invoke("open_folder_select", { path });
  },

  async cleanupCache(): Promise<CacheCleanupResult> {
    if (!isTauriRuntime()) {
      return {
        fileCount: 42,
        bytesFreed: 18_450_000,
        message: "Cleaned 42 cached files (17.6 MB).",
      };
    }
    return invoke<CacheCleanupResult>("cleanup_cache");
  },

  async resetAllData(): Promise<AppStateSnapshot> {
    if (!isTauriRuntime()) {
      previewCourses = [];
      previewHistory = [];
      return {
        hasApiKey: false,
        apiKey: "",
        lastOutputPath: "",
        preferredModelId: "gemini-4-hydrogen",
        themePreference: previewTheme,
        courseHistory: [],
        tokensThisWeek: 0,
        tokensThisMonth: 0,
        totalGenerations: 0,
        importedFromLegacy: false,
      };
    }
    return invoke<AppStateSnapshot>("reset_all_data");
  },

  async pickSlidesPdf(): Promise<string | null> {
    if (!isTauriRuntime()) {
      return "C:\\Users\\yaser\\Desktop\\Lecture07_Recurrences.pdf";
    }
    const selected = await dialogOpen({
      title: "Select Lecture Slides PDF",
      multiple: false,
      filters: [{ name: "PDF Documents", extensions: ["pdf"] }],
    });
    return typeof selected === "string" ? selected : null;
  },

  async pickBookPdfs(): Promise<string[]> {
    if (!isTauriRuntime()) {
      return ["C:\\Users\\yaser\\Desktop\\CLRS_Introduction_to_Algorithms.pdf"];
    }
    const selected = await dialogOpen({
      title: "Select Reference Book PDFs",
      multiple: true,
      filters: [{ name: "PDF Documents", extensions: ["pdf"] }],
    });
    if (Array.isArray(selected)) return selected;
    if (typeof selected === "string") return [selected];
    return [];
  },

  async pickOutputFolder(): Promise<string | null> {
    if (!isTauriRuntime()) {
      return "C:\\Users\\yaser\\Documents\\Obsidian\\University";
    }
    const selected = await dialogOpen({
      title: "Select Output Folder",
      directory: true,
      multiple: false,
    });
    return typeof selected === "string" ? selected : null;
  },

  async listenGenerationProgress(cb: (u: ProgressUpdate) => void): Promise<UnlistenFn> {
    if (!isTauriRuntime()) return () => {};
    return listen<ProgressUpdate>("generation:progress", (e) => cb(e.payload));
  },

  async listenGenerationChunk(cb: (chunk: string) => void): Promise<UnlistenFn> {
    if (!isTauriRuntime()) return () => {};
    return listen<string>("generation:chunk", (e) => cb(e.payload));
  },

  async listenGenerationReset(cb: (md: string) => void): Promise<UnlistenFn> {
    if (!isTauriRuntime()) return () => {};
    return listen<string>("generation:reset_preview", (e) => cb(e.payload));
  },

  async listenSlidesReady(cb: (paths: string[]) => void): Promise<UnlistenFn> {
    if (!isTauriRuntime()) return () => {};
    return listen<string[]>("generation:slides_ready", (e) => cb(e.payload));
  },

  async listenChatChunk(cb: (e: { streamId: string; chunk: string }) => void): Promise<UnlistenFn> {
    if (!isTauriRuntime()) return () => {};
    return listen<{ streamId: string; chunk: string }>("chat:chunk", (e) => cb(e.payload));
  },

  async listenDragDrop(
    cb: (event: { type: "over" | "drop" | "leave"; paths: string[]; x: number; y: number }) => void
  ): Promise<UnlistenFn> {
    if (!isTauriRuntime()) return () => {};
    const win = getCurrentWindow();
    return win.onDragDropEvent((ev) => {
      if (ev.payload.type === "over") {
        cb({ type: "over", paths: [], x: ev.payload.position.x, y: ev.payload.position.y });
      } else if (ev.payload.type === "drop") {
        cb({
          type: "drop",
          paths: ev.payload.paths,
          x: ev.payload.position.x,
          y: ev.payload.position.y,
        });
      } else {
        cb({ type: "leave", paths: [], x: 0, y: 0 });
      }
    });
  },

  windowControls: {
    minimize: () => (isTauriRuntime() ? getCurrentWindow().minimize() : Promise.resolve()),
    toggleMaximize: () =>
      isTauriRuntime() ? getCurrentWindow().toggleMaximize() : Promise.resolve(),
    close: () => (isTauriRuntime() ? getCurrentWindow().close() : Promise.resolve()),
    isMaximized: () => (isTauriRuntime() ? getCurrentWindow().isMaximized() : Promise.resolve(false)),
  },

  previewSampleMarkdown: PREVIEW_MARKDOWN,
  previewSampleSlides: PREVIEW_SLIDES,
};
