import { useEffect, useMemo, useState } from 'react'
import { Badge, Button, Checkbox, Empty, Input, Modal, SegmentedControl, Select, Switch, Tabs, cn, toast } from '@toolforge/ui'
import type { Manifest } from '@toolforge/plugin-ui-sdk'
import { useErrorMessage } from '@toolforge/plugin-ui-sdk'
import { invoke } from '@tauri-apps/api/core'
import { CloudDownload, LayoutGrid, PackageSearch, Search, SquareArrowOutUpRight, Trash2 } from 'lucide-react'
import { useTranslation } from 'react-i18next'
import { CATEGORIES, normalizeCategory } from '../lib/categories'
import { ToolTile } from '../plugins/ToolIcon'
import { usePluginText } from '../plugins/usePluginText'
import { useApp } from '../stores/app'
import { toolStatus, usePrefs, type ToolStatus } from '../stores/prefs'
import { MarketOnline } from './MarketOnline'
import { Page } from './Page'
import { useToolConfig } from './PluginConfig'
import { PluginDetail } from './PluginDetail'
import { ToolActions } from './ToolActions'

type Filter = 'all' | 'changed' | 'hidden'

const STATUS_VARIANT: Record<Exclude<ToolStatus, 'seen'>, 'success' | 'info'> = { new: 'success', updated: 'info' }

function matches(manifest: Manifest, query: string, text: (m: Manifest, v: string) => string) {
  if (!query) return true
  const haystack = [text(manifest, manifest.name), text(manifest, manifest.description), manifest.id, ...manifest.keywords].join(' ').toLowerCase()
  return query
    .toLowerCase()
    .split(/\s+/)
    .every((word) => haystack.includes(word))
}

export function Market() {
  const { t } = useTranslation()
  const text = usePluginText()
  const plugins = useApp((s) => s.plugins)
  const openTool = useApp((s) => s.openTool)
  const hidden = usePrefs((s) => s.hiddenTools)
  const seen = usePrefs((s) => s.seenVersions)
  const setHidden = usePrefs((s) => s.setToolHidden)
  const markSeen = usePrefs((s) => s.markToolsSeen)
  const [query, setQuery] = useState('')
  const [category, setCategory] = useState('all')
  const [filter, setFilter] = useState<Filter>('all')
  const [selected, setSelected] = useState<Manifest | null>(null)
  const [tab, setTab] = useState<'tools' | 'online'>('tools')
  const errorMessage = useErrorMessage()
  const config = useToolConfig(plugins)
  /** 在线安装的插件（可以卸载）；内置插件不在其中 */
  const [installedIds, setInstalledIds] = useState<string[]>([])
  const [busy, setBusy] = useState<string | null>(null)
  /** 勾选的工具；只有在线安装的工具可以勾选（批量卸载） */
  const [checked, setChecked] = useState<ReadonlySet<string>>(() => new Set())
  const [bulkUninstall, setBulkUninstall] = useState<Manifest[] | null>(null)

  useEffect(() => {
    invoke<{ id: string }[]>('plugin_installed')
      .then((list) => setInstalledIds(list.map((info) => info.id)))
      .catch(() => {})
  }, [plugins])

  const uninstall = async (manifest: Manifest, quiet = false) => {
    setBusy(manifest.id)
    try {
      await invoke('plugin_uninstall', { pluginId: manifest.id })
      if (!quiet) toast.success(t('market.online.uninstalled', { name: text(manifest, manifest.name), id: manifest.id }))
      return true
    } catch (error) {
      toast.error(errorMessage(error))
      return false
    } finally {
      setBusy(null)
    }
  }

  const toggleChecked = (id: string, on: boolean) =>
    setChecked((current) => {
      const next = new Set(current)
      if (on) next.add(id)
      else next.delete(id)
      return next
    })

  const uninstallChecked = async (manifests: Manifest[]) => {
    setBulkUninstall(null)
    setChecked(new Set())
    // 逐个卸载，单个失败不影响其余项，结束后汇总
    let done = 0
    for (const manifest of manifests) {
      if (await uninstall(manifest, true)) done += 1
    }
    if (done > 0) toast.success(t('market.online.bulkUninstalled', { count: done }))
  }

  const changed = plugins.filter((p) => toolStatus(p, seen) !== 'seen')
  const list = useMemo(
    () =>
      plugins
        // 旧分类按别名归位，未知分类在筛选「其他」时也要能看到
        .filter((p) => category === 'all' || normalizeCategory(p.category) === category)
        .filter((p) => filter !== 'changed' || toolStatus(p, seen) !== 'seen')
        .filter((p) => filter !== 'hidden' || hidden.includes(p.id))
        .filter((p) => matches(p, query.trim(), text))
        .sort((a, b) => text(a, a.name).localeCompare(text(b, b.name))),
    [plugins, category, filter, hidden, seen, query, text],
  )

  /** 当前筛选结果中可以卸载（在线安装）的工具 */
  const removable = list.filter((p) => installedIds.includes(p.id))
  // 已卸载的工具不再算作勾选（渲染时求交集，不用 effect 同步状态）
  const checkedManifests = plugins.filter((p) => checked.has(p.id) && installedIds.includes(p.id))
  const checkedCount = checkedManifests.length

  // 详情抽屉的功能说明来自选中插件的 help 命名空间
  const help = selected ? t('help', { ns: selected.id, returnObjects: true, defaultValue: [] }) : []
  const helpLines = Array.isArray(help) ? (help as string[]) : []

  return (
    <Page title={t('nav.market')} description={t('market.subtitle', { count: plugins.length })}>
      <div className="mb-5">
        <Tabs
          value={tab}
          onValueChange={setTab}
          items={[
            { value: 'tools', label: t('market.tabs.tools'), icon: <LayoutGrid /> },
            { value: 'online', label: t('market.tabs.online'), icon: <CloudDownload /> },
          ]}
        />
      </div>
      {tab === 'online' ? (
        <MarketOnline />
      ) : (
        <>
      <div className="mb-5 flex flex-wrap items-center gap-3">
        <Input value={query} onChange={(event) => setQuery(event.target.value)} placeholder={t('market.search')} aria-label={t('market.search')} leading={<Search />} wrapperClassName="min-w-60 flex-1" />
        <Select<string>
          value={category}
          onValueChange={setCategory}
          className="w-36"
          aria-label={t('market.category')}
          options={[{ value: 'all', label: t('market.allCategories') }, ...CATEGORIES.map(({ id }) => ({ value: id, label: t(`category.${id}`) }))]}
        />
        <SegmentedControl<Filter>
          value={filter}
          onValueChange={setFilter}
          aria-label={t('market.filter')}
          options={[
            { value: 'all', label: t('market.filters.all') },
            { value: 'changed', label: t('market.filters.changed', { count: changed.length }) },
            { value: 'hidden', label: t('market.filters.hidden', { count: hidden.length }) },
          ]}
        />
        {changed.length > 0 && (
          <Button variant="ghost" onClick={() => markSeen(plugins)}>
            {t('market.markSeen')}
          </Button>
        )}
      </div>
      {checkedCount > 0 && (
        <div className="sticky top-0 z-dropdown mb-3 flex flex-wrap items-center gap-2 rounded-card border border-border bg-elevated px-3 py-2 shadow-card">
          <span className="text-[13px] text-fg">{t('market.online.selectedCount', { count: checkedCount })}</span>
          <Button size="sm" variant="ghost" disabled={removable.length === 0} onClick={() => setChecked(new Set(removable.map((p) => p.id)))}>
            {t('market.selectRemovable', { count: removable.length })}
          </Button>
          <Button size="sm" variant="ghost" onClick={() => setChecked(new Set())}>
            {t('market.online.clearSelection')}
          </Button>
          <Button size="sm" variant="danger" className="ml-auto" disabled={busy !== null} onClick={() => setBulkUninstall(checkedManifests)}>
            <Trash2 />
            {t('market.online.uninstallSelected', { count: checkedCount })}
          </Button>
        </div>
      )}
      {list.length === 0 ? (
        <Empty className="py-24" icon={<PackageSearch />} title={t('market.empty')} />
      ) : (
        <div className="grid grid-cols-[repeat(auto-fill,minmax(280px,1fr))] gap-3">
          {list.map((manifest) => {
            const status = toolStatus(manifest, seen)
            const isHidden = hidden.includes(manifest.id)
            const canRemove = installedIds.includes(manifest.id)
            return (
              <div
                key={manifest.id}
                className={cn(
                  'flex flex-col gap-3 rounded-card border bg-surface p-4 shadow-card',
                  checked.has(manifest.id) ? 'border-primary' : 'border-border',
                  isHidden && 'opacity-60',
                )}
              >
                <div className="flex items-start gap-3">
                {/* 内置工具不能卸载，不提供勾选 */}
                {canRemove && (
                  <Checkbox
                    className="mt-1"
                    checked={checked.has(manifest.id)}
                    onCheckedChange={(on) => toggleChecked(manifest.id, on)}
                    aria-label={t('market.online.selectItem', { name: text(manifest, manifest.name) })}
                  />
                )}
                <button type="button" onClick={() => setSelected(manifest)} className="flex min-w-0 flex-1 items-start gap-3 rounded-control text-left outline-none focus-visible:ring-2 focus-visible:ring-ring">
                  <ToolTile manifest={manifest} />
                  <div className="min-w-0 flex-1">
                    <div className="flex items-center gap-1.5">
                      <p className="truncate text-sm font-semibold text-fg">{text(manifest, manifest.name)}</p>
                      {status !== 'seen' && <Badge variant={STATUS_VARIANT[status]}>{t(`market.status.${status}`)}</Badge>}
                    </div>
                    <p className="mt-1 line-clamp-2 text-xs leading-relaxed text-fg-muted">{text(manifest, manifest.description)}</p>
                  </div>
                </button>
                </div>
                <div className="mt-auto flex items-center gap-2 text-[11px] text-fg-subtle">
                  <span>{t('market.version', { version: manifest.version })}</span>
                  <span>·</span>
                  <span>{t(`category.${normalizeCategory(manifest.category)}`, { defaultValue: manifest.category })}</span>
                  <div className="ml-auto">
                    <ToolActions
                      name={text(manifest, manifest.name)}
                      supported={config.supported(manifest.id)}
                      onConfigure={() => config.configure(manifest)}
                      onOpen={() => openTool(manifest.id)}
                      hidden={isHidden}
                      onToggleHidden={() => setHidden(manifest.id, !isHidden)}
                      removable={installedIds.includes(manifest.id)}
                      busy={busy === manifest.id}
                      onUninstall={() => void uninstall(manifest)}
                    />
                  </div>
                </div>
              </div>
            )
          })}
        </div>
      )}
        </>
      )}
      <PluginDetail
        info={
          selected && {
            id: selected.id,
            name: text(selected, selected.name),
            description: text(selected, selected.description),
            version: selected.version,
            category: selected.category,
            keywords: selected.keywords,
            permissions: selected.permissions,
            functionsCount: Object.keys(selected.functions).length,
            platforms: selected.platforms,
            sensitive: selected.sensitive,
            helpLines,
          }
        }
        icon={selected && <ToolTile manifest={selected} size="lg" />}
        originBadge={<Badge variant="success">{t('market.builtin')}</Badge>}
        actions={
          selected && (
            <>
              <Button
                variant="primary"
                onClick={() => {
                  setSelected(null)
                  openTool(selected.id)
                }}
              >
                <SquareArrowOutUpRight />
                {t('market.open')}
              </Button>
              <label className="ml-auto flex items-center gap-2 text-[13px] text-fg">
                <Switch size="sm" checked={!hidden.includes(selected.id)} onCheckedChange={(on) => setHidden(selected.id, !on)} aria-label={t('market.visible')} />
                {t('market.visible')}
              </label>
            </>
          )
        }
        onConfigure={
          selected && config.supported(selected.id)
            ? () => {
                const manifest = selected
                setSelected(null)
                config.configure(manifest)
              }
            : undefined
        }
        onClose={() => setSelected(null)}
      />
      <Modal
        open={bulkUninstall !== null}
        onOpenChange={(open) => !open && setBulkUninstall(null)}
        title={t('market.online.bulkUninstallTitle', { count: bulkUninstall?.length ?? 0 })}
        closeLabel={t('common:close')}
        footer={
          <>
            <Button onClick={() => setBulkUninstall(null)}>{t('common:cancel')}</Button>
            <Button variant="danger" onClick={() => bulkUninstall && void uninstallChecked(bulkUninstall)}>
              <Trash2 />
              {t('market.online.bulkUninstallConfirm', { count: bulkUninstall?.length ?? 0 })}
            </Button>
          </>
        }
      >
        <ul className="space-y-1 px-5 pb-5 text-[13px] text-fg">
          {(bulkUninstall ?? []).map((manifest) => (
            <li key={manifest.id}>
              {text(manifest, manifest.name)}
              <span className="ml-2 font-mono text-[11px] text-fg-subtle">{manifest.id}</span>
            </li>
          ))}
        </ul>
      </Modal>
      {config.dialog}
    </Page>
  )
}
