import { createContext, useContext, useMemo, type ReactNode } from "react";

export type Locale = "zh-CN" | "en-US";

const zhCN = {
  "nav.dashboard": "控制台",
  "nav.allClips": "全部录像",
  "nav.settings": "参数与规则",
  "nav.gamesGroup": "游戏 / 软件分组",
  "nav.manageRules": "管理规则",
  "nav.desktop": "桌面",
  "nav.minimizeDestroy": "退到托盘并释放界面内存",
  "common.save": "保存配置",
  "common.saving": "保存中...",
  "common.back": "返回",
  "common.openFolder": "打开录像目录",
  "common.revealFile": "打开文件位置",
  "common.chooseDir": "选择目录",
  "common.refresh": "刷新",
  "common.add": "添加",
  "common.running": "运行中",
  "common.stopped": "已停止",
  "common.standby": "待命",
  "common.recording": "录制中",
  "common.muted": "已静音",
  "common.on": "开启",
  "dash.title": "控制台",
  "dash.instantReplay": "即时回放",
  "dash.manualRecord": "手动录制",
  "dash.microphone": "麦克风",
  "dash.screenshot": "无损截图",
  "dash.bookmark": "高光打点",
  "dash.activeTarget": "当前目标与策略",
  "dash.audioRouting": "当前音画分离路由",
  "dash.ringBuffer": "智能双模式环形缓冲",
  "dash.presets": "全局音画分离快捷预设",
  "dash.gameAudio": "游戏进程音",
  "dash.systemAudio": "系统总声音",
  "dash.micAudio": "麦克风",
  "dash.sepFormat": "独立音频格式",
  "dash.ram": "内存",
  "dash.diskSpill": "磁盘溢写",
  "dash.recentShot": "最近截图",
  "lib.count": "共 {n} 个片段",
  "lib.empty": "录像库暂时为空",
  "lib.emptyGame": "「{game}」暂无录像",
  "lib.emptyHint": "保存即时回放或停止手动录制后，片段与独立音轨会自动归档显示在这里。",
  "lib.noEmbeddedAudio": "纯画面无内嵌音",
  "lib.sepTracks": "独立音轨 ×{n}",
  "lib.hasMic": "含麦",
  "preview.micOn": "麦克风声音：开",
  "preview.micOff": "麦克风声音：关",
  "preview.tracks": "伴生音轨与文件",
  "preview.bookmarks": "高光书签 ({n})",
  "preview.noBookmarks": "该片段暂无书签标记",
  "settings.title": "参数与规则",
  "settings.language": "界面语言",
  "settings.tab.video": "画质与多屏",
  "settings.tab.audio": "音画分离",
  "settings.tab.storage": "回放与存储",
  "settings.tab.rules": "游戏规则与自动化",
} as const;

export type MessageKey = keyof typeof zhCN;

const enUS: Record<MessageKey, string> = {
  "nav.dashboard": "Dashboard",
  "nav.allClips": "All Clips",
  "nav.settings": "Settings & Rules",
  "nav.gamesGroup": "Games / Apps",
  "nav.manageRules": "Manage",
  "nav.desktop": "Desktop",
  "nav.minimizeDestroy": "Hide to tray & free UI RAM",
  "common.save": "Save Config",
  "common.saving": "Saving...",
  "common.back": "Back",
  "common.openFolder": "Open Output Folder",
  "common.revealFile": "Reveal File",
  "common.chooseDir": "Browse",
  "common.refresh": "Refresh",
  "common.add": "Add",
  "common.running": "Active",
  "common.stopped": "Stopped",
  "common.standby": "Standby",
  "common.recording": "REC",
  "common.muted": "Muted",
  "common.on": "On",
  "dash.title": "Dashboard",
  "dash.instantReplay": "Instant Replay",
  "dash.manualRecord": "Manual Record",
  "dash.microphone": "Microphone",
  "dash.screenshot": "Screenshot",
  "dash.bookmark": "Bookmark",
  "dash.activeTarget": "Target & Profile",
  "dash.audioRouting": "Audio Separation Routing",
  "dash.ringBuffer": "Hybrid Ring Buffer",
  "dash.presets": "Quick Audio Presets",
  "dash.gameAudio": "Game Audio",
  "dash.systemAudio": "System Audio",
  "dash.micAudio": "Microphone",
  "dash.sepFormat": "Standalone Format",
  "dash.ram": "RAM",
  "dash.diskSpill": "Disk Spill",
  "dash.recentShot": "Last Screenshot",
  "lib.count": "{n} clip(s)",
  "lib.empty": "No clips yet",
  "lib.emptyGame": "No clips for \"{game}\"",
  "lib.emptyHint": "Saved replays and recordings with separated audio tracks will appear here automatically.",
  "lib.noEmbeddedAudio": "Video only (no embedded audio)",
  "lib.sepTracks": "Separated ×{n}",
  "lib.hasMic": "Mic",
  "preview.micOn": "Mic Audio: On",
  "preview.micOff": "Mic Audio: Off",
  "preview.tracks": "Tracks & Sidecar Files",
  "preview.bookmarks": "Bookmarks ({n})",
  "preview.noBookmarks": "No bookmarks in this clip",
  "settings.title": "Settings & Rules",
  "settings.language": "Language",
  "settings.tab.video": "Video & Display",
  "settings.tab.audio": "Audio Routing",
  "settings.tab.storage": "Replay & Storage",
  "settings.tab.rules": "Game Rules & Auto",
};

const dictionaries: Record<Locale, Record<MessageKey, string>> = {
  "zh-CN": zhCN,
  "en-US": enUS,
};

export interface I18nContextValue {
  locale: Locale;
  t: (key: MessageKey, params?: Record<string, string | number>) => string;
}

const I18nContext = createContext<I18nContextValue>({
  locale: "zh-CN",
  t: (key) => zhCN[key],
});

export function normalizeLocale(raw?: string): Locale {
  return raw === "en-US" ? "en-US" : "zh-CN";
}

export function I18nProvider({
  locale,
  children,
}: {
  locale: Locale;
  children: ReactNode;
}) {
  const value = useMemo<I18nContextValue>(() => {
    const dict = dictionaries[locale];
    return {
      locale,
      t: (key, params) => {
        let msg: string = dict[key] ?? zhCN[key] ?? key;
        if (params) {
          for (const [k, v] of Object.entries(params)) {
            msg = msg.split(`{${k}}`).join(String(v));
          }
        }
        return msg;
      },
    };
  }, [locale]);

  return <I18nContext.Provider value={value}>{children}</I18nContext.Provider>;
}

export function useI18n() {
  return useContext(I18nContext);
}
