import { useState } from 'react'
import { Button, Input, NumberInput, Panel, Spinner, Switch } from '@toolforge/ui'
import { CopyButton, usePlugin, usePluginState } from '@toolforge/plugin-ui-sdk'
import { Disc3, ListPlus, RotateCcw, Trophy } from 'lucide-react'
import { Field, MetaBadge, SeedField, ToggleRow, useRun, type Meta, type SeedProps } from './shared'

interface Segment {
  label: string
  weight: number
  start: number
  end: number
  color: string
}
interface WheelResult extends Meta {
  winners: string[]
  segments: Segment[]
  svg: string
  prize?: string | null
  total: number
}

export function WheelTab({ seed, setSeed }: SeedProps) {
  const { t, errorMessage } = usePlugin()
  const [items, setItems] = usePluginState('wheel.items', '')
  const [count, setCount] = usePluginState('wheel.count', 1)
  const [weighted, setWeighted] = usePluginState('wheel.weighted', false)
  const [prize, setPrize] = usePluginState('wheel.prize', '')
  // 逐轮奖项状态：累计中奖名单 + 轮次 + 本轮是否已记入
  const [honorees, setHonorees] = usePluginState<string[]>('wheel.honorees', [])
  const [round, setRound] = usePluginState('wheel.round', 0)
  const [recorded, setRecorded] = useState(true)
  const { result, error, pending, run } = useRun<WheelResult>()

  const spin = () => {
    setRecorded(true)
    run('wheel', {
      items,
      count,
      weighted,
      prize: prize.trim() || undefined,
      seed: seed.trim() || undefined,
      exclude: honorees,
    })
  }

  /** 把本轮中奖者记入累计名单，下一轮从转盘剔除 */
  const record = () => {
    if (!result || recorded) return
    setHonorees((prev) => [...prev, ...result.winners])
    setRecorded(true)
  }

  const totalLines = items.split('\n').filter((l) => l.trim()).length
  const remaining = totalLines - honorees.length

  return (
    <div className="grid h-full min-h-0 grid-cols-[320px_minmax(0,1fr)] gap-3">
      <Panel
        icon={<Disc3 />}
        title={t('ui.names')}
        bodyClassName="space-y-2 overflow-auto p-3"
        extra={pending && <Spinner className="size-3.5" />}
      >
        <Field label={t('ui.names')}>
          <textarea
            value={items}
            onChange={(event) => setItems(event.target.value)}
            spellCheck={false}
            aria-label={t('api.wheel.items')}
            className="h-40 w-full resize-none rounded-control border border-border bg-surface p-2 text-xs text-fg outline-none focus-visible:ring-2 focus-visible:ring-ring"
          />
        </Field>
        <ToggleRow label={t('api.wheel.weighted')}>
          <Switch checked={weighted} onCheckedChange={setWeighted} aria-label={t('api.wheel.weighted')} />
        </ToggleRow>
        <Field label={t('api.wheel.count')}>
          <NumberInput size="sm" value={count} onValueChange={setCount} min={1} max={50} className="w-24" aria-label={t('api.wheel.count')} />
        </Field>
        <Field label={t('ui.prize')}>
          <Input
            size="sm"
            value={prize}
            onChange={(event) => setPrize(event.target.value)}
            placeholder={t('ui.prize')}
            aria-label={t('ui.prize')}
          />
        </Field>
        <SeedField seed={seed} setSeed={setSeed} />
        <div className="flex items-center gap-2">
          <Button size="sm" onClick={spin} disabled={pending || !items.trim() || remaining <= 0}>
            <Disc3 />
            {t('ui.spin')}
          </Button>
          <Button
            size="sm"
            variant="secondary"
            onClick={() => {
              setHonorees([])
              setRound(0)
              setRecorded(true)
            }}
            disabled={honorees.length === 0}
          >
            <RotateCcw />
            {t('ui.reset')}
          </Button>
          {honorees.length > 0 && (
            <span className="text-xs text-fg-muted">{t('ui.excludedNote', { count: honorees.length })}</span>
          )}
        </div>
        {error ? <p className="text-xs text-danger">{errorMessage(error)}</p> : null}
      </Panel>
      <div className="flex min-h-0 flex-col gap-3">
        <Panel
          icon={<Disc3 />}
          title={result ? `${t('ui.round', { count: round + (recorded ? 0 : 1) })} ${result.prize ? `· ${result.prize}` : ''}` : t('ui.wheelTab')}
          bodyClassName="flex flex-col items-center gap-2 p-3"
          extra={<MetaBadge meta={result} seed={seed} />}
        >
          {result ? (
            <>
              <div className="w-80" dangerouslySetInnerHTML={{ __html: result.svg }} />
              <div className="flex items-center gap-2">
                {result.winners.map((winner) => (
                  <span key={winner} className="rounded-full bg-primary-soft px-3 py-1 text-sm font-medium text-primary-fg">
                    {winner}
                  </span>
                ))}
                <CopyButton text={result.winners.join('\n')} />
                <Button size="sm" variant="secondary" onClick={record} disabled={recorded}>
                  <ListPlus />
                  {t('ui.winners')}
                </Button>
              </div>
            </>
          ) : (
            <div className="flex h-64 w-80 items-center justify-center rounded-full border border-border bg-surface-2 text-xs text-fg-subtle">
              {t('ui.spin')}
            </div>
          )}
        </Panel>
        <Panel
          icon={<Trophy />}
          title={`${t('ui.winners')} (${honorees.length})`}
          className="min-h-0 flex-1"
          bodyClassName="min-h-0 overflow-auto space-y-1.5 p-3"
        >
          {honorees.map((name, index) => (
            <p key={`${name}-${index}`} className="border-t border-border py-1 text-xs text-fg first:border-t-0 first:pt-0">
              {name}
            </p>
          ))}
          {honorees.length === 0 && <p className="text-xs text-fg-subtle">{t('ui.spin')}</p>}
        </Panel>
      </div>
    </div>
  )
}
