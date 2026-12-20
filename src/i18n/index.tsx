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
  "dash.saveReplay": "保存回放",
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
  "settings.tab.hotkeys": "快捷键",
  "rules.dropTitle": "拖拽 .exe 或桌面快捷方式 (.lnk) 到此处",
  "rules.dropHint": "无需提前启动游戏，自动解析目标程序并添加规则",
  "rules.pickFile": "选择 .exe / 快捷方式",
  "rules.manualTitle": "手动添加规则",
  "rules.namePlaceholder": "显示名称（如 无畏契约）",
  "rules.exePlaceholder": "进程名（如 game.exe）",
  "rules.titlePlaceholder": "窗口标题关键词（可选）",
  "rules.searchPlaceholder": "搜索规则名称或进程名...",
  "rules.addedNotice": "已添加规则：{name}（{exe}）— 请点击右上角「保存配置」生效",
  "rules.existsNotice": "已存在进程规则：{exe}",
  "rules.empty": "暂无匹配的规则。你可以直接拖入快捷方式、手动填写，或从下方运行程序中添加。",
  "rules.runningTitle": "从当前运行程序一键添加",
  "rules.configuredTitle": "已配置的游戏 / 软件规则",
  "rules.action.replay": "自动即时回放",
  "rules.action.record": "自动全程录制",
  "rules.action.both": "回放+录制",
  "rules.action.ignore": "忽略",
  "rules.target.window": "锁定窗口",
  "rules.target.monitor": "整个屏幕",
  "rules.followGlobal": "跟随全局默认",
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
  "dash.saveReplay": "Save Replay",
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
  "settings.tab.hotkeys": "Hotkeys",
  "rules.dropTitle": "Drop .exe or desktop shortcut (.lnk) here",
  "rules.dropHint": "No need to launch the game first — target executable is resolved automatically",
  "rules.pickFile": "Browse .exe / .lnk",
  "rules.manualTitle": "Add Rule Manually",
  "rules.namePlaceholder": "Display name (e.g. Valorant)",
  "rules.exePlaceholder": "Executable (e.g. game.exe)",
  "rules.titlePlaceholder": "Window title keyword (optional)",
  "rules.searchPlaceholder": "Search rule name or exe...",
  "rules.addedNotice": "Added rule: {name} ({exe}) — click Save Config to apply",
  "rules.existsNotice": "Rule already exists for: {exe}",
  "rules.empty": "No matching rules. Drop a shortcut, add manually, or pick from running apps below.",
  "rules.runningTitle": "Quick-Add from Running Apps",
  "rules.configuredTitle": "Configured Game / App Rules",
  "rules.action.replay": "Auto Replay",
  "rules.action.record": "Auto Record",
  "rules.action.both": "Replay + Record",
  "rules.action.ignore": "Ignore",
  "rules.target.window": "Window",
  "rules.target.monitor": "Monitor",
  "rules.followGlobal": "Use global default",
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
