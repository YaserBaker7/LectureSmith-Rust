export type OutputFormat = "Obsidian" | "HTML" | "PDF";
export type LectureMode = "MissedLecture" | "AttendedLecture";
export type NoteLanguage = "Auto" | "English" | "Danish";
export type SlideProcessingMode = "TextOnly" | "OcrEnhanced" | "VisionAI";
export type NavTab = "studio" | "history" | "settings";

export interface UploadedBook {
  fileName: string;
  filePath: string;
  chapterInfo: string;
}

export interface UploadedSlides {
  fileName: string;
  filePath: string;
}

export interface GeminiModelInfo {
  id: string;
  displayName: string;
  isFree: boolean;
  outputTokenLimit?: number | null;
  inputTokenLimit?: number | null;
  supportsThinking: boolean;
  isDeprecated: boolean;
  pricingSummary?: string | null;
}

export interface ModelValidationResult {
  isKeyValid: boolean;
  validationMessage: string;
  models: GeminiModelInfo[];
}

export interface AppStateSnapshot {
  hasApiKey: boolean;
  apiKey: string;
  lastOutputPath: string;
  preferredModelId: string;
  themePreference: "Dark" | "Light" | string;
  courseHistory: string[];
  tokensThisWeek: number;
  tokensThisMonth: number;
  totalGenerations: number;
  importedFromLegacy: boolean;
}

export interface ChatMessageDto {
  content: string;
  isUser: boolean;
  timestamp: string;
}

export interface HistorySessionDto {
  id: string;
  timestamp: string;
  courseName: string;
  lectureTitle: string;
  slidesFileName: string;
  outputFilePath: string;
  fileExists: boolean;
  format: OutputFormat;
  mode: LectureMode;
  markdownContent: string;
  chatHistory: ChatMessageDto[];
}

export interface SlideThumbnail {
  slideNumber: number;
  imagePath: string;
}

export interface TokenEstimate {
  estimatedTokens: number;
  slideCount: number;
  includesVision: boolean;
}

export interface ProgressUpdate {
  message: string;
  percentage: number;
}

export interface GenerationRequest {
  courseName: string;
  format: OutputFormat;
  mode: LectureMode;
  language: NoteLanguage;
  extraNotes: string;
  outputPath: string;
  selectedModelId: string;
  enableThinking: boolean;
  outputTokenLimit?: number | null;
  supportsThinking?: boolean | null;
  slideProcessing: SlideProcessingMode;
  slidesPath: string;
  slidesFileName: string;
  bookFiles: UploadedBook[];
  skippedSlides: number[];
}

export interface GenerationResult {
  markdownContent: string;
  slideImagePaths: string[];
  inputTokens: number;
  outputTokens: number;
  outputFilePath: string;
  sessionId: string;
}

export interface CacheCleanupResult {
  fileCount: number;
  bytesFreed: number;
  message: string;
}

export interface ChatSendRequest {
  streamId: string;
  sessionId?: string | null;
  modelId: string;
  thinkingEnabled: boolean;
  outputTokenLimit?: number | null;
  supportsThinking?: boolean | null;
  lectureMarkdown: string;
  history: ChatMessageDto[];
  message: string;
}
