import { invoke } from '@tauri-apps/api/core'
import { create } from 'zustand'
import type { Manifest } from '@toolforge/plugin-ui-sdk'
import { registerInstalled } from '../plugins/modules'
import { usePrefs } from './prefs'

export type Route =
  | { view: 'home' }
  | { view: 'tool'; pluginId: string }
  | { view: 'favorites' }
  | { view: 'recent' }
  | { view: 'history' }
  | { view: 'market' }
  | { view: 'settings' }
  | { view: 'about' }

export interface AppInfo {
  version: string
  os: string
  arch: string
  tauriVersion: string
  webviewVersion: string | null
  dataDir: string | null
  logDir: string | null
}

/// 在线插件后台加载进度（Rust 启动线程逐个编译，逐个推送）
export interface LoadProgress {
  total: number
  done: number
  finished: boolean
}

interface AppState {
  ready: boolean
  info: AppInfo | null
  plugins: Manifest[]
  /** 在线插件后台加载进度；null 表示没有在加载 */
  pluginProgress: LoadProgress | null
  favorites: string[]
  recent: string[]
  route: Route
  /** 打开的标签页（首个固定为首页，不可关闭） */
  tabs: Route[]
  activeTab: number
  paletteOpen: boolean
  /** 待交给工具的内容（带着内容打开工具时） */
  launch: { pluginId: string; text: string; label: string | null; seq: number } | null
  /** 退出确认框（Rust 请求的序号，0 表示未打开） */
  quitRequest: number
  setQuitRequest: (seq: number) => void
  load: () => Promise<void>
  /** 在线插件安装、更新或卸载后重新读取插件列表 */
  reloadPlugins: () => Promise<void>
  setPluginProgress: (progress: LoadProgress | null) => void
  navigate: (route: Route) => void
  closeTab: (index: number) => void
  closeOthers: (index: number) => void
  closeRight: (index: number) => void
  openTool: (pluginId: string) => void
  openToolWith: (pluginId: string, text: string, label?: string) => void
  takeLaunch: (pluginId: string) => { text: string; label: string | null } | null
  toggleFavorite: (pluginId: string) => Promise<void>
  setPaletteOpen: (open: boolean) => void
}

export const useApp = create<AppState>((set, get) => ({
  ready: false,
  info: null,
  plugins: [],
  pluginProgress: null,
  favorites: [],
  recent: [],
  route: { view: 'home' },
  tabs: [{ view: 'home' }],
  activeTab: 0,
  paletteOpen: false,
  launch: null,
  quitRequest: 0,
  setQuitRequest: (quitRequest) => set({ quitRequest }),

  load: async () => {
    const [info, plugins, favorites, recent] = await Promise.all([
      invoke<AppInfo>('app_info'),
      invoke<Manifest[]>('plugin_list'),
      invoke<string[]>('favorites_list'),
      invoke<string[]>('recent_list'),
    ])
    await registerInstalled(plugins).catch(() => {})
    set({ info, plugins, favorites, recent, ready: true })
    // 后台线程可能在界面监听进度事件前就开始了，主动查询一次兜底
    try {
      const progress = await invoke<LoadProgress>('plugin_load_progress')
      if (!progress.finished) set({ pluginProgress: progress })
    } catch {
      // 旧版本宿主没有这个命令，忽略
    }
    // 首次启动时把现有工具记为已看过，之后新增或更新的工具在工具市场中标出
    const prefs = usePrefs.getState()
    if (!prefs.seenVersions) prefs.markToolsSeen(plugins)
  },

  reloadPlugins: async () => {
    const plugins = await invoke<Manifest[]>('plugin_list')
    await registerInstalled(plugins).catch(() => {})
    const route = get().route
    // 当前打开的插件被卸载时回到首页
    const gone = route.view === 'tool' && !plugins.some((p) => p.id === route.pluginId)
    set({ plugins, pluginProgress: null, ...(gone ? { route: { view: 'home' } as Route } : {}) })
  },

  setPluginProgress: (pluginProgress) => set({ pluginProgress }),

  navigate: (route) =>
    set((state) => {
      const same = (a: Route, b: Route) =>
        a.view === b.view && (a.view !== 'tool' || b.view !== 'tool' || a.pluginId === b.pluginId)
      const index = state.tabs.findIndex((tab) => same(tab, route))
      if (index >= 0) {
        return { route, tabs: state.tabs, activeTab: index, paletteOpen: false }
      }
      return { route, tabs: [...state.tabs, route], activeTab: state.tabs.length, paletteOpen: false }
    }),

  closeTab: (index) =>
    set((state) => {
      const tab = state.tabs[index]
      if (!tab || tab.view === 'home') return state
      const tabs = state.tabs.filter((_, i) => i !== index)
      let activeTab = state.activeTab
      if (index < state.activeTab) activeTab -= 1
      else if (index === state.activeTab) activeTab = Math.min(activeTab, tabs.length - 1)
      return { tabs, activeTab, route: tabs[activeTab] ?? { view: 'home' } }
    }),

  closeOthers: (index) =>
    set((state) => {
      const sameTab = (a: Route, b: Route) =>
        a.view === b.view && (a.view !== 'tool' || b.view !== 'tool' || a.pluginId === b.pluginId)
      const keep = state.tabs.filter((_, i) => i === 0 || i === index)
      const activeTab = Math.max(keep.findIndex((tab) => sameTab(tab, state.tabs[index])), 0)
      return { tabs: keep, activeTab: Math.max(activeTab, 0), route: keep[Math.max(activeTab, 0)] ?? state.route }
    }),

  closeRight: (index) =>
    set((state) => {
      const tabs = state.tabs.filter((_, i) => i <= index)
      const activeTab = Math.min(state.activeTab, tabs.length - 1)
      return { tabs, activeTab, route: tabs[activeTab] ?? state.route }
    }),

  openTool: (pluginId) => {
    const manifest = pluginById(get().plugins, pluginId)
    if (manifest) usePrefs.getState().markToolsSeen([manifest])
    set((state) => ({
      route: { view: 'tool', pluginId },
      paletteOpen: false,
      recent: [pluginId, ...state.recent.filter((id) => id !== pluginId)].slice(0, 12),
    }))
    invoke('recent_touch', { pluginId }).catch(() => {})
  },

  openToolWith: (pluginId, text, label) => {
    set((state) => ({ launch: { pluginId, text, label: label ?? null, seq: (state.launch?.seq ?? 0) + 1 } }))
    get().openTool(pluginId)
  },

  takeLaunch: (pluginId) => {
    const launch = get().launch
    if (launch?.pluginId !== pluginId) return null
    set({ launch: null })
    return { text: launch.text, label: launch.label }
  },

  toggleFavorite: async (pluginId) => {
    const favored = await invoke<boolean>('favorite_toggle', { pluginId })
    const rest = get().favorites.filter((id) => id !== pluginId)
    set({ favorites: favored ? [pluginId, ...rest] : rest })
  },

  setPaletteOpen: (paletteOpen) => set({ paletteOpen }),
}))

export const pluginById = (plugins: Manifest[], id: string) => plugins.find((p) => p.id === id)
