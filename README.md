# 🎓 LectureSmith — Rust Edition

[![Rust](https://img.shields.io/badge/Backend-Rust%20%2B%20Tauri%20v2-orange.svg?logo=rust)](https://tauri.app/)
[![React](https://img.shields.io/badge/Frontend-React%2019%20%2B%20TypeScript-61DAFB.svg?logo=react)](https://react.dev/)
[![Platform](https://img.shields.io/badge/Platform-Windows%20x64-blue.svg)](#)
[![Version](https://img.shields.io/badge/Version-v5.0.0-success.svg)](https://github.com/YaserBaker7/LectureSmith-Rust/releases)
[![License](https://img.shields.io/badge/License-MIT-green.svg)](LICENSE)

A fast, minimalist, Apple/Codex-inspired desktop rewrite of **[LectureSmith](https://github.com/YaserBaker7/LectureSmith)** built from scratch with **Rust + Tauri v2 + React 19 + TypeScript + KaTeX**.

Transforms university lecture slides (PDF) and optional reference textbook chapters into exam-ready study notes using the **Google Gemini API**, with native LaTeX math rendering, interactive slide skipping, seamless slide rewind/continuation, follow-up Q&A studio, and export to **Obsidian Markdown (`.md`)**, **self-contained HTML (`.html`)**, or **printable PDF (`.pdf`)**.

---

## 📸 Screenshots

| Dark Mode | Light Mode |
| :---: | :---: |
| ![LectureSmith Rust Dark Mode](docs/screenshots/dark-mode.png) | ![LectureSmith Rust Light Mode](docs/screenshots/light-mode.png) |

---

## 🚀 Key Highlights

### 🦀 100% Native Rust Backend (`src-tauri/src/`)
* **Direct Async SSE Streaming**: Streams responses directly from Google Gemini (`reqwest` + native Windows Schannel TLS) with dynamic thinking support (`thinkingConfig`), multimodal Vision AI, exponential backoff retry, and instant cancellation.
* **Live Model Catalog Discovery**: Fetches available Gemini models dynamically and enriches them with official tier & pricing metadata (`catalog.rs`).
* **Native PDFium Engine**: Fast PDF text extraction and high-resolution slide rendering with deterministic SHA-256 disk caching (`pdf.rs`).
* **Parallel Local OCR**: Supports Tesseract OCR (with automatic `eng.traineddata` download) plus native Windows WinRT OCR fallback (`ocr.rs`).
* **Seamless Slide Rewind & Continuation**: Automatically recovers from mid-deck truncations and appends a Key Concepts Summary table (`generator.rs`).
* **Secure Windows DPAPI Storage**: Encrypts API keys locally in `%APPDATA%\LectureSmithRust` (`crypto.rs`) and performs a **one-time read-only import** of your existing C# LectureSmith settings, courses, token stats, and history without modifying original data.
* **Multi-Format Export**: Exports directly to Obsidian `.md`, self-contained base64 `.html` with MathJax, or printable `.pdf` via headless Edge/Chrome (`exporter.rs`).

### ✨ Minimalist React + TypeScript Studio (`src/`)
* **Refined Graphite & Alabaster Themes**: Clean 3-tier surface hierarchy with zero-flash Dark & Light mode switching.
* **Distraction-Free Workspace**: Custom frameless titlebar, collapsible sidebar with quick-jump Recent Lectures, collapsible Study Engine inspector, and resizable Follow-up Q&A split pane.
* **Rich Academic Rendering**: Real KaTeX inline & display LaTeX math, `SLIDE XX` eyebrow headings, Slide Quick-Jump outline popover, interactive Slide Lightbox (`←`/`→`/`Esc`), code blocks with copy button, and Obsidian callouts.
* **Power-User Shortcuts**: `Ctrl+1/2/3` (Studio / History / Settings), `Ctrl+B` (Sidebar), `Ctrl+I` (Focus Reading Mode), `Ctrl+N` (New Lecture).

---

## 🛠️ Tech Stack

| Layer | Technology |
|---|---|
| **Desktop Shell & Backend** | Rust, Tauri v2, Tokio, Reqwest (Schannel TLS) |
| **Frontend UI** | React 19, TypeScript, Vite, Tailwind CSS v4, Lucide Icons |
| **Math & Markdown** | `react-markdown`, `remark-math`, `rehype-katex`, KaTeX, `remark-gfm` |
| **PDF & OCR** | Native PDFium (`pdfium.dll`), Tesseract OCR, Windows WinRT OCR |
| **Security & Packaging** | Windows DPAPI Encryption, Inno Setup 6 Windows Installer |

---

## 📥 Download & Installation

### Windows Setup Installer (Recommended)
1. Go to [GitHub Releases](https://github.com/YaserBaker7/LectureSmith-Rust/releases).
2. Download **`LectureSmith-Rust-Setup-v5.0.0.exe`**.
3. Run the installer — includes Start Menu & Desktop shortcuts, bundled `pdfium.dll`, and a clean Windows uninstaller. No Rust, Node.js, or .NET runtime required.

### Build from Source
```powershell
npm install
.\build.ps1
```

### Run Backend Unit Tests
```powershell
.\build.ps1 -TestOnly
```

### Build Windows Setup Installer (.exe)
```powershell
.\build.ps1
& "$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe" installer.iss
```
The installer is generated at `Output/LectureSmith-Rust-Setup-v5.0.0.exe`.

---

## ⚙️ Quick Setup

1. Get a free Gemini API key from [Google AI Studio](https://aistudio.google.com/app/apikey).
2. Open **Settings** in LectureSmith, paste your key, and validate. *(If you previously used the C# version of LectureSmith, your API key, courses, and history are imported automatically!)*
3. Drop in a lecture slides PDF, choose your depth & format, and click **Generate Lecture Notes**.

---

## 📄 License

This project is licensed under the MIT License — see the [LICENSE](LICENSE) file for details.
