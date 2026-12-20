# FrameVault

> **自由分发与 AI 编写声明 / License & AI Notice**  
> 本项目遵循 **[MIT 协议](./LICENSE)** 自由分发、修改与使用；代码与文档由 **AI 辅助编写完成**，请在使用前自行评估与测试。  
> This project is freely distributed, modifiable, and usable under the **[MIT License](./LICENSE)**. Code and documentation were written with **AI assistance** — please review and test before relying on it.

**轻量级 Windows 即时回放与音画分离录屏工具（Tauri v2 + Rust + 系统原生 WebView2）。**  
**Lightweight Windows instant replay & audio-separated screen recorder built with Tauri v2 + Rust + native WebView2.**

---

## 核心特性 / Key Features

- **后台零 WebView2 内存占用 / Zero-WebView2 Background Footprint**  
  关闭或退到托盘时彻底销毁 WebView2 渲染进程，仅保留轻量原生 Rust 服务与系统托盘。  
  Destroys the WebView2 renderer when closed/minimized to tray; only the tiny native Rust service stays resident.
- **2 小时即时回放与分段保存 / 2-Hour Instant Replay & Sub-Clip Save**  
  GOP 对齐滚动缓冲，支持一键保存最近 `30s / 1m / 5m / 全部`；开启/暂停回放需二次确认防误触。  
  GOP-aligned rolling buffer with `30s / 1m / 5m / Full` quick saves and double-confirmation start/pause.
- **WASAPI 音画分离与设备锁定 / Audio Separation & Device Lock**  
  扬声器 Loopback 与麦克风独立捕获，可内嵌或导出同名 `WAV / FLAC / AAC` 独立音轨；支持锁定具体设备、`0%–200%` 增益、三态麦克风（常开 / 静音 / 按住说话 PTT）与实时电平条。  
  Capture speaker loopback and microphone independently as embedded tracks or standalone `WAV / FLAC / AAC` sidecar files. Lock exact speaker & mic devices with `0%–200%` gain, 3-state mic mode (`Always On / Muted / Push-to-Talk`), and live VU meters.
- **达芬奇暖灰琥珀调色台 / DaVinci Warm Amber Editing Desk**  
  4 套暗房预设、自定义强调色 Hex、直角/微圆角切换、`90% / 100% / 110%` 字号缩放、标准/紧凑密度及中英双语（`zh-CN / en-US`）。  
  4 darkroom themes, custom accent hex, sharp/soft corners, `90% / 100% / 110%` font scale, density toggle, and `zh-CN / en-US` i18n.
- **可视化裁剪时间轴与媒体库 / Visual Trim Timeline & Media Library**  
  双入出点时间轴（`Space / I / O / ← →`）、无损 `-c copy` 同步裁剪伴生音轨、星标锁定防误删、标题/标签、多选批量删除、书签导出章节 TXT / CSV。  
  Dual-handle trim bar (`Space / I / O / ← →`), lossless `-c copy` export syncing sidecar audio, star-lock protection, custom title/tags, batch delete, and Chapters TXT / CSV bookmark export.
- **按游戏自动化与剪贴板截图 / Per-Game Automation & Clipboard Screenshot**  
  支持拖入 `.exe`/`.lnk` 快捷方式自动解析规则、按游戏覆盖鼠标光标与麦模式、隐私模式切回桌面软暂停、按键录制全局热键、截图三模式自动写入 Windows 剪贴板。  
  Drag-and-drop `.exe`/`.lnk` shortcut rules, per-game `draw_mouse` and mic-mode overrides, privacy soft-pause on desktop, press-to-record global hotkeys, and 3-mode screenshot with Windows clipboard copy.
- **配置自动保存 / Auto-Save Configuration**  
  所有设置与热键改动自动防抖保存，重启无需重新调整。  
  Every setting and hotkey change auto-saves immediately — no manual save button needed after editing.

---

## 本地开发 / Development

```bash
npm install
npm run build
cd src-tauri && cargo test --lib
npm run tauri dev
```

## 自动发布 / Releases & Automated Publishing

- **测试版 / Beta**: [`v0.1.0-beta.1`](https://github.com/xiaoxnmv/framevault/releases/tag/v0.1.0-beta.1) (pre-release)
- **正式版 / Stable**: [`v0.1.0`](https://github.com/xiaoxnmv/framevault/releases/tag/v0.1.0)

推送任意 `v*` 标签（如 `v0.2.0`、`v0.2.0-beta.1`、`v0.2.0-t1`）将自动触发 `.github/workflows/release.yml` 构建 Windows `.exe`/`.msi`、自动生成中英双语说明与提交日志并发布到 GitHub Releases（含 `-alpha` / `-beta` / `-rc` / `-test` / `-t` 的标签自动标为测试版 Pre-release）。  
Pushing any `v*` tag automatically triggers `.github/workflows/release.yml` to build Windows `.exe`/`.msi` bundles, generate release notes from commits, and publish a GitHub Release (tags containing `-alpha` / `-beta` / `-rc` / `-test` / `-t` are automatically marked as pre-release).

## 许可协议 / License

[MIT](./LICENSE)
