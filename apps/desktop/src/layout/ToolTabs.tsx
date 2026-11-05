import { useRef } from 'react'
import { useTranslation } from 'react-i18next'
import { DropdownMenu, cn } from '@toolforge/ui'
import { X } from 'lucide-react'
import { useApp, type Route } from '../stores/app'

/** 标签标题：工具显示插件名，页面视图用导航文案 */
function tabLabel(route: Route, t: (key: string) => string, pluginName: (id: string) => string | null): string {
  switch (route.view) {
    case 'tool':
      return pluginName(route.pluginId) ?? route.pluginId
    case 'home':
      return t('app.nav.home')
    case 'favorites':
      return t('app.nav.favorites')
    case 'recent':
      return t('app.nav.recent')
    case 'history':
      return t('app.nav.history')
    case 'market':
      return t('app.tabs.market')
    case 'settings':
      return t('app.tabs.settings')
    case 'about':
      return t('app.tabs.about')
  }
}

export function ToolTabs() {
  const { t } = useTranslation()
  const tabs = useApp((s) => s.tabs)
  const activeTab = useApp((s) => s.activeTab)
  const navigate = useApp((s) => s.navigate)
  const closeTab = useApp((s) => s.closeTab)
  const closeOthers = useApp((s) => s.closeOthers)
  const closeRight = useApp((s) => s.closeRight)
  const plugins = useApp((s) => s.plugins)
  const menuRef = useRef<HTMLButtonElement | null>(null)

  const pluginName = (id: string) => {
    const manifest = plugins.find((p) => p.id === id)
    return manifest ? manifest.name : null
  }

  if (tabs.length <= 1) {
    return null
  }

  return (
    <div
      role="tablist"
      aria-label={t('app.tabs.label')}
      className="flex shrink-0 items-center gap-1 overflow-x-auto border-b border-border bg-surface px-2"
    >
      {tabs.map((tab, index) => {
        const active = index === activeTab
        const closable = tab.view !== 'home'
        const label = tabLabel(tab, (key) => t(key), pluginName)
        return (
          <div
            key={`${tab.view}-${tab.view === 'tool' ? tab.pluginId : ''}`}
            className={cn(
              'group relative flex shrink-0 items-center gap-1 rounded-t-control border border-b-0 px-2.5 py-1.5 text-[12.5px]',
              active ? 'border-border bg-active text-fg' : 'border-transparent text-fg-muted hover:bg-hover',
            )}
            onContextMenu={(event) => {
              event.preventDefault()
              menuRef.current?.click()
            }}
          >
            <button
              type="button"
              role="tab"
              aria-selected={active}
              onClick={() => navigate(tab)}
              onMouseDown={(event) => {
                // 中键关闭
                if (event.button === 1 && closable) {
                  event.preventDefault()
                  closeTab(index)
                }
              }}
              className="max-w-44 truncate outline-none"
              title={label}
            >
              {label}
            </button>
            {closable && (
              <button
                type="button"
                aria-label={t('app.tabs.close', { name: label })}
                onClick={(event) => {
                  event.stopPropagation()
                  closeTab(index)
                }}
                className="rounded-sm p-0.5 text-fg-subtle opacity-0 outline-none hover:bg-active hover:text-fg group-hover:opacity-100 focus-visible:opacity-100"
              >
                <X className="size-3" />
              </button>
            )}
            <DropdownMenu
              trigger={
                <button
                  ref={menuRef}
                  type="button"
                  aria-label={t('app.tabs.menu', { name: label })}
                  className="rounded-sm p-0.5 text-fg-subtle outline-none hover:bg-active hover:text-fg"
                >
                  {'⋯'}
                </button>
              }
              placement="bottom-start"
              items={[
                { key: 'close', label: t('app.tabs.close', { name: label }), disabled: !closable, onSelect: () => closeTab(index) },
                { key: 'closeOthers', label: t('app.tabs.closeOthers'), onSelect: () => closeOthers(index) },
                { key: 'closeRight', label: t('app.tabs.closeRight'), onSelect: () => closeRight(index) },
              ]}
            />
          </div>
        )
      })}
    </div>
  )
}
