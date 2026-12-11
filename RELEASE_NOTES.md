# LectureSmith — Rust Edition v5.0.0

A ground-up rewrite of **LectureSmith** built with **Rust + Tauri v2 + React 19 + TypeScript + KaTeX**, delivering dramatically faster startup, lower memory footprint, and a clean minimalist studio UI.

## What's New in v5.0.0

- **100% Native Rust Backend**: Async Gemini SSE streaming (`reqwest` + Windows Schannel TLS), dynamic thinking config support, multimodal Vision AI, and automatic exponential backoff retries.
- **Native PDFium & Parallel OCR**: Fast slide text extraction and crisp slide rendering with SHA-256 disk caching, plus Tesseract & Windows WinRT OCR fallback.
- **Minimalist Apple / Codex-Inspired UI**: Frameless window with refined Dark (Graphite) and Light (Alabaster) modes, collapsible sidebar, focus reading mode (`Ctrl+I`), and resizable Follow-up Q&A pane.
- **Real KaTeX Math & Slide Lightbox**: Crisp LaTeX math rendering, `SLIDE XX` navigation outline, clickable slide previews (`←`/`→`/`Esc`), and syntax-highlighted code blocks.
- **Seamless Migration**: Automatically performs a one-time read-only import of your API key, courses, token stats, and lecture history from the original C# LectureSmith.
- **Multi-Format Export**: Export directly to Obsidian Markdown (`.md`), self-contained HTML (`.html`), or printable PDF (`.pdf`).

## Installation

1. Download **`LectureSmith-Rust-Setup-v5.0.0.exe`** below.
2. Run the installer and follow the setup wizard (no runtime dependencies required — `pdfium.dll` and WebView2 loader are bundled).
3. Launch **LectureSmith Rust** from your Start Menu or Desktop shortcut.
