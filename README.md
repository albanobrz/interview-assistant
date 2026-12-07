# Interview Helper

An open-source, lightweight, local-first desktop application (**Linux & Windows**) designed to help both technical and non-technical candidates prepare for job interviews and receive real-time AI coaching — powered by your own AI provider.

## Features

### 1. Global Multi-AI Connection + Offline Local Whisper
- Connect once to **Google Gemini**, **OpenAI**, **Groq**, **Anthropic Claude**, or any **OpenAI-Compatible / Local** endpoint (**Ollama**, **LM Studio**, **OpenRouter**, **DeepSeek**).
- **Fetch Live Models** button queries your connected API key directly so the app stays compatible with new models automatically.
- **Built-in Speech-to-Text choices**:
  - **Auto (Active AI):** Google Gemini handles audio + text natively with 1 single free-tier API key; OpenAI and Groq use Whisper on the same key.
  - **Local Whisper (100% Free & Offline):** Embedded `whisper.cpp` (`whisper-rs`) with a 1-click in-app model manager (`Tiny ~75 MB`, `Base ~148 MB`, `Small ~488 MB`) — enables live audio even with text-only LLMs like **Claude** or **Ollama**.
  - **Dedicated Cloud Whisper:** Pair Claude or Ollama with a saved Groq or OpenAI Whisper key.
- API keys are stored locally in your **OS Keyring** (with automatic `0600` local fallback on minimal Linux desktops).

### 2. Guided Career Profile & AI Brain Dump Organizer
- Never start from a blank page: comes pre-loaded with a structured career template (Professional Summary, Work Experience with metrics, Key Projects, **STAR Behavioral Stories**, Skills, Education & Languages).
- Import existing **`.pdf`**, **`.md`**, or **`.txt`** resumes directly.
- **Brain Dump → AI Organizer:** paste unstructured career notes or your resume, choose your output language, and let your AI structure it cleanly without fabricating facts.

### 3. Automated Company & Role Research (No Extra Search API Key)
- Enter a **Company Name** and **Target Role** (plus optional website URL and job description).
- Built-in web search (DuckDuckGo + concurrent readable page extraction) generates a scannable **1-page pre-interview briefing** containing:
  - Company Snapshot (products, business model, customers)
  - Culture, Values & Recent Highlights
  - Role Alignment tailored to your Career Profile
  - **Questions to Ask — HR / Recruiter**
  - **Questions to Ask — Technical / Hiring Manager**
- Save multiple applications, switch active targets in 1 click, edit, or export to `.md`.

### 4. Live Interview Room & Compact Always-on-Top Mode
- **Dual Audio Capture** separating `[Interviewer]` (system output loopback: Google Meet, Zoom, Teams) and `[You]` (microphone) with live VU meters, pre-interview **Test Audio Levels**, and adjustable voice sensitivity (**Sensitive / Balanced / Noisy Room**).
  - **Linux:** Native PipeWire / PulseAudio `.monitor` loopback + mic (`pactl` / `parec`).
  - **Windows:** Native WASAPI loopback + mic (`cpal`).
- **Context-Aware Modes:** `HR / Behavioral`, `Technical`, or `Mixed` — switchable live mid-interview.
- **Scannable Formats:** `Bullet Points` (2-second glance while speaking) or `Detailed Answer`.
- **One-Click Live Actions:** `Answer Now` (`Alt+A`), `Shorter (Bullets)`, `STAR Format`, `Go Deeper (Tech)`, manual question bar, in-session **Company Cheat Sheet**, and **Export Session Notes (`.md`)**.
- **Compact / Always on Top Mode:** shrink to a floating `410×660` panel pinned right next to your webcam.

---

## Privacy & Local-First Storage

Interview Helper has **no backend servers and no telemetry**. Your career profile, company briefings, and keys stay on your computer:
- **Linux:** `~/.local/share/org.interviewhelper.app/`
- **Windows:** `%APPDATA%\org.interviewhelper.app\`

Requests go directly from your machine to the AI provider you configured (and Hugging Face only if you explicitly download a Local Whisper model).

---

## Development Setup

### Prerequisites
- **Node.js** (v20+)
- **Rust** (`rustup` / `cargo`)
- **CMake & Clang** (for building Local Whisper via `whisper-rs`)
- **Linux (Ubuntu / Pop!_OS 24.04+)**:
  ```bash
  sudo apt update && sudo apt install -y \
    libwebkit2gtk-4.1-dev build-essential cmake clang libclang-dev \
    curl wget file libxdo-dev libssl-dev libayatana-appindicator3-dev \
    librsvg2-dev pulseaudio-utils
  ```
- **Windows**: WebView2 (pre-installed on Windows 10/11), Visual Studio C++ Build Tools, CMake, and LLVM/Clang.

### Run Locally
```bash
npm install
npm run tauri dev
```

### Build Production Installer
```bash
npm run tauri build
```

### Automated GitHub Releases
Push a version tag (e.g., `git tag v0.1.0 && git push origin v0.1.0`) to trigger [.github/workflows/release.yml](.github/workflows/release.yml), which automatically builds draft releases for **Linux** (`.AppImage`, `.deb`) and **Windows** (`.exe`, `.msi`).

---

## Contributing

Contributions are welcome! Please read [CONTRIBUTING.md](CONTRIBUTING.md) to get started.

## License

MIT — see [LICENSE](LICENSE).
