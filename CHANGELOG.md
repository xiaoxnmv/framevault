# Changelog

All notable changes to **FrameVault** are documented in this file.
This project adheres to [Semantic Versioning](https://semver.org/) and [Conventional Commits](https://www.conventionalcommits.org/).

## [0.1.0] - 2026-12-21

### Added
- **Auto-Save Configuration**: Settings and hotkey resets now auto-save immediately with a 450ms debounce — no manual click or reconfiguration after restart required.
- **DaVinci Warm Amber Theme & Full UI Customization**: Default warm amber palette (`#d99a2b`), 4 darkroom presets, custom accent hex picker, sharp/soft corners, 90%/100%/110% font scale, and comfortable/compact density.
- **Hardware Video Recording & 2-Hour Instant Replay**: DXGI `ddagrab` + `NVENC / AMF / QSV` (`CBR / VBR / CQP`), dynamic multi-monitor `output_idx` selection, `draw_mouse` global & per-game override, and sub-clip replay saves (`30s / 1m / 5m / Full`).
- **WASAPI Audio Separation & Device Selection**: Independent speaker loopback & microphone capture with selectable devices, `0%–200%` gain, 3-state mic mode (`Always On / Muted / Push-to-Talk`), live VU meters, and standalone `WAV / FLAC / AAC` sidecar export.
- **Screenshot to Windows Clipboard**: 3 switchable modes (`Save + Copy`, `Clipboard Only`, `Save Only`), multi-monitor aware, `PNG / JPG` quality control, and native Windows `CF_DIB` clipboard copy.
- **Visual Timeline Trimmer & Media Library**: DaVinci-style dual-handle timeline (`Space / I / O / ← →`), independent game/mic preview volume, conditional mic toggle, star-lock protection, rename/tags, batch delete skipping starred clips, and Chapters TXT / CSV bookmark export.
- **Game Rules & Low-Memory Tray**: Drag-and-drop `.exe`/`.lnk` shortcut resolution, rule search, privacy soft-pause on desktop, native tray confirmation for replay toggle, WebView2 destroy-on-close, and OS-synced autostart.
- **i18n**: Complete `zh-CN` / `en-US` localization across UI and tray menu.

### Fixed
- Removed bright white native browser spinner arrows on number inputs and added custom darkroom `<select>` / `<range>` styling.
- Fixed live RIFF/WAVE header flushing so Instant Replay saves always include valid audio.
- Fixed autostart state synchronization with Windows registry and deferred WebView2 destroy for smooth hide/restore.

## [0.1.0-beta.1] - 2026-12-21

### Added
- Initial public beta featuring Tauri v2 + Rust + WebView2 architecture, hardware-accelerated capture, audio-separated recording, 2-hour rolling replay buffer, per-game profiles, press-to-record global hotkeys, and `zh-CN` / `en-US` i18n.
