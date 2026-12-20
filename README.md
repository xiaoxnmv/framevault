# FrameVault

> **自由分发与 AI 编写声明 / Notice**: 本项目遵循 **MIT 协议自由分发、修改与使用**；代码与文档由 **AI 辅助编写完成**，请在使用前自行评估与测试。

Lightweight Windows instant replay & audio-separated screen recorder built with **Tauri v2 + Rust + native WebView2**.

## Key Features

- **Zero-WebView2 Background Footprint**: Destroys the WebView2 renderer when closed/minimized to tray; only the tiny native Rust service remains resident.
- **2-Hour Instant Replay + Sub-Clip Save**: GOP-aligned rolling buffer with `30s / 1m / 5m / Full` quick saves and double-confirmation start/pause.
- **Audio Separation & Device Lock**: Capture system/game loopback and microphone independently as embedded tracks or standalone `WAV / FLAC / AAC` sidecar files. Lock exact speaker & mic devices with `0%–200%` gain, 3-state mic mode (`Always On / Muted / Push-to-Talk`), and live VU meters.
- **DaVinci Warm Amber Editing Desk**: 4 darkroom themes, custom accent hex, sharp/soft corners, `90% / 100% / 110%` font scale, density toggle, and `zh-CN / en-US` i18n.
- **Visual Trim Timeline & Media Library**: Dual-handle trim bar (`Space / I / O / ← →`), lossless `-c copy` export syncing sidecar audio, star-lock deletion protection, custom title/tags, batch delete, and Chapters TXT / CSV bookmark export.
- **Per-Game Automation & Clipboard Screenshot**: Drag-and-drop `.exe`/`.lnk` shortcut rules, `draw_mouse` and mic-mode per-game overrides, privacy soft-pause on desktop, press-to-record global hotkeys, and 3-mode screenshot with Windows clipboard copy.
- **Auto-Save Config**: Every setting and hotkey change auto-saves immediately — no manual save button needed after editing.

## Development

```bash
npm install
npm run build
cd src-tauri && cargo test --lib
npm run tauri dev
```

## Releases & Automated Publishing

- **Beta**: `v0.1.0-beta.1` (pre-release)
- **Stable**: `v0.1.0`
- Pushing any tag matching `v*` (e.g. `v0.2.0` or `v0.2.0-beta.1` / `v0.2.0-t1`) automatically triggers `.github/workflows/release.yml` to build the Windows executable/installer, generate release notes from commits, and publish a GitHub Release (tags containing `-alpha`/`-beta`/`-rc`/`-test`/`-t` are marked as pre-release automatically).

## License

[MIT](./LICENSE)
