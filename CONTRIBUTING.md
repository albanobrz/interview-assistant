# Contributing to Interview Helper

Thank you for considering contributing to **Interview Helper**! Every improvement — from bug fixes and UI polish to new AI providers or platform audio enhancements — is welcome.

## Project Structure

```text
├── src/                        # React 19 + TypeScript + Tailwind CSS v4 frontend
│   ├── components/             # Shared UI (Sidebar, TopBar, MarkdownView, DarkSelect)
│   ├── pages/                  # SetupAI, CareerProfile, CompanyResearch, InterviewRoom
│   ├── stores/                 # Zustand global state
│   └── lib/                    # TypeScript contracts and Tauri IPC wrappers
├── src-tauri/                  # Tauri v2 (Rust) backend
│   └── src/
│       ├── ai/                 # Multi-provider LLM + cloud audio transcription
│       ├── audio/              # Cross-platform loopback/mic capture, VAD & Local Whisper
│       ├── interview/          # Live session orchestrator & specialized prompts
│       ├── research/           # Built-in DuckDuckGo search & page text extractor
│       ├── storage/            # Local JSON/Markdown persistence & OS Keyring storage
│       └── commands/           # Tauri IPC commands exposed to the frontend
└── .github/workflows/          # Automated CI and Linux/Windows Release pipelines
```

## Development Setup

### Prerequisites
- **Node.js** 20+
- **Rust** (`rustup` / `cargo`)
- **CMake & Clang** (for building embedded Local Whisper via `whisper-rs`)
- **Linux (Ubuntu / Pop!_OS / Debian)**:
  ```bash
  sudo apt update && sudo apt install -y \
    libwebkit2gtk-4.1-dev build-essential cmake clang libclang-dev \
    curl wget file libxdo-dev libssl-dev libayatana-appindicator3-dev librsvg2-dev \
    pulseaudio-utils
  ```
- **Windows**: WebView2 Runtime (built into Windows 10/11), Visual Studio C++ Build Tools, CMake, and LLVM/Clang.

### Running Locally
```bash
npm install
npm run tauri dev
```

### Running Checks Before Opening a PR
```bash
npm run build
cargo test --manifest-path src-tauri/Cargo.toml
```

## Guidelines
- Keep the user interface in **English** while keeping interview coaching and preparation outputs multilingual.
- Maintain a **100% local-first** design: never introduce third-party telemetry or proxy servers.
- Keep commits focused and include unit tests in Rust for new parsing, audio, or provider logic.
