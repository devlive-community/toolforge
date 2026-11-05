import { useEffect, useMemo, useState } from 'react'
import { NumberInput, Panel, Select, Spinner } from '@toolforge/ui'
import { CopyButton, useDebouncedCall, usePlugin } from '@toolforge/plugin-ui-sdk'
import { ArrowLeftRight } from 'lucide-react'

interface UnitInfo {
  id: string
  symbol: string
}
interface CategoryInfo {
  id: string
  base: string
  note: string
  units: UnitInfo[]
}
interface Converted {
  unit: string
  symbol: string
  value: string
}
interface ConvertOut {
  category: string
  input: string
  results: Converted[]
}

export default function UnitConverter() {
  const { call, t, errorMessage } = usePlugin()
  const [catalog, setCatalog] = useState<CategoryInfo[] | null>(null)
  const [categoryId, setCategoryId] = useState<string | null>(null)
  const [from, setFrom] = useState<string | null>(null)
  const [value, setValue] = useState('1') // tf-allow: 默认值
  const [precision, setPrecision] = useState(6) // tf-allow: 默认值
  const [error, setError] = useState<unknown>(null)

  useEffect(() => {
    let mounted = true
    call<CategoryInfo[]>('catalog')
      .then((list) => {
        if (!mounted) return
        setCatalog(list)
        setCategoryId(list[0]?.id ?? null)
        setFrom(list[0]?.units[0]?.id ?? null)
      })
      .catch((caught) => setError(caught))
    return () => {
      mounted = false
    }
  }, [call])

  const category = catalog?.find((c) => c.id === categoryId) ?? null
  // 派生：类别切换后 from 不在当前类别时回退到第一个单位
  const effectiveFrom =
    category && category.units.some((u) => u.id === from)
      ? from
      : (category?.units[0]?.id ?? null)

  const converted = useDebouncedCall<ConvertOut>(
    categoryId && effectiveFrom ? 'convert' : null,
    { category: categoryId, from: effectiveFrom, value, precision },
    [categoryId, effectiveFrom, value, precision],
  )
  const out = converted.result
  const pending = converted.pending

  const options = useMemo(
    () =>
      category?.units.map((u) => ({
        value: u.id,
        label: t(`units.${u.id}`, { defaultValue: u.symbol }),
      })) ?? [],
    [category, t],
  )

  return (
    <div className="flex h-full min-h-0 flex-col gap-3">
      <Panel icon={<ArrowLeftRight />} title={t('functions.convert')} bodyClassName="space-y-2 p-3" extra={pending && <Spinner className="size-3.5" />}>
        <div className="grid grid-cols-2 gap-2">
          <label className="space-y-1 text-xs text-fg-muted">
            <span>{t('categories.label')}</span>
            <Select
              value={categoryId ?? ''}
              onValueChange={(id) => setCategoryId(String(id))}
              aria-label={t('categories.label')}
              options={catalog?.map((c) => ({ value: c.id, label: t(`categories.${c.id}`) })) ?? []}
            />
          </label>
          <label className="space-y-1 text-xs text-fg-muted">
            <span>{t('fromUnit')}</span>
            <Select
              value={effectiveFrom ?? ''}
              onValueChange={(id) => setFrom(String(id))}
              aria-label={t('fromUnit')}
              options={options}
            />
          </label>
        </div>
        <div className="flex items-center gap-2">
          <div className="min-w-0 flex-1"><NumberInput value={Number(value) || 0} onValueChange={(v) => setValue(String(v))} aria-label={t('value')} /></div>
          <label className="flex shrink-0 items-center gap-1.5 text-xs text-fg-muted">
            {t('precision')}
            <input
              type="number"
              min={1}
              max={12}
              value={precision}
              onChange={(event) => setPrecision(Number(event.target.value))}
              className="w-16 rounded-control border border-border bg-surface px-2 py-1 text-xs text-fg outline-none focus-visible:ring-2 focus-visible:ring-ring"
              aria-label={t('precision')}
            />
          </label>
        </div>
        {category?.note && <p className="text-[11px] text-warning">{t('fxNote', { date: category.note })}</p>}
        {error ? <p className="text-xs text-danger">{errorMessage(error)}</p> : null}
      </Panel>
      <Panel icon={<ArrowLeftRight />} title={t('results')} className="min-h-0 flex-1" bodyClassName="min-h-0 overflow-auto space-y-1 p-3">
        {out?.results.map((row) => (
          <button
            key={row.unit}
            type="button"
            onClick={() => setValue(row.value.replace(/,/g, ''))}
            className="flex w-full items-center justify-between gap-3 rounded-control px-2 py-1.5 text-left hover:bg-hover"
          >
            <span className="text-xs text-fg-muted">
              {t(`units.${row.unit}`, { defaultValue: row.symbol })}
              <span className="ml-1.5 font-mono text-[11px] text-fg-subtle">{row.symbol}</span>
            </span>
            <span className="flex min-w-0 items-center gap-1">
              <span className="truncate font-mono text-sm text-fg" title={row.value}>
                {row.value}
              </span>
              <CopyButton text={row.value} />
            </span>
          </button>
        ))}
      </Panel>
    </div>
  )
}
