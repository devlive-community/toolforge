import { useRef, useState, type FormEvent } from 'react'
import { Badge, Button, CodeEditor, DropdownMenu, Empty, Input, Panel, Spinner, Tabs, toast } from '@toolforge/ui'
import { host, useLaunchInput, usePlugin } from '@toolforge/plugin-ui-sdk'
import { ChevronDown, Download, Globe, ListChecks, Play, RefreshCw, Search, Square } from 'lucide-react'
import { ExpiryBadge, ResultCard, useDate } from './Card.tsx'
import { useRdap } from './data.ts'
import { expiry, toCsv } from './logic.ts'
import { DEFAULT_QUEUE, runQueue, type JobState } from './queue.ts'
import type { Lookup, PlanItem } from './types.ts'

type Tab = 'single' | 'batch'

function Single({ rdap }: { rdap: ReturnType<typeof useRdap> }) {
  const { t, errorMessage } = usePlugin()
  const [input, setInput] = useState('')
  const [busy, setBusy] = useState(false)
  const [current, setCurrent] = useState<{ lookup: Lookup; fromCache: boolean; at: number } | null>(null)
  const [error, setError] = useState<string | null>(null)

  const run = async (text: string, refresh = false) => {
    if (!text.trim() || busy) return
    setBusy(true)
    setError(null)
    try {
      const plan = await rdap.plan(text)
      const item = plan.items[0]
      if (!item?.domain) {
        setError(errorMessage({ code: item?.error ?? 'domain.empty', params: { input: text } }))
        return
      }
      const result = await rdap.lookup(item.domain, { refresh, followRegistrar: true })
      setCurrent({ ...result, at: Date.now() })
    } catch (reason) {
      setError(errorMessage(reason))
    } finally {
      setBusy(false)
    }
  }

  useLaunchInput((text) => {
    setInput(text.trim())
    void run(text)
  })

  const submit = (event: FormEvent) => {
    event.preventDefault()
    void run(input)
  }

  return (
    <Panel
      icon={<Search />}
      title={t('single.title')}
      extra={busy && <Spinner className="size-3.5 text-fg-subtle" />}
      actions={
        current && (
          <Button size="sm" disabled={busy} onClick={() => void run(current.lookup.domain, true)}>
            <RefreshCw />
            {t('single.refresh')}
          </Button>
        )
      }
      footer={current?.fromCache ? <span>{t('single.cached')}</span> : <span>{t('single.footer')}</span>}
      className="h-full"
      bodyClassName="space-y-3 overflow-auto p-3"
    >
      <form onSubmit={submit} className="flex gap-2">
        <Input
          value={input}
          onChange={(event) => setInput(event.target.value)}
          placeholder={t('single.placeholder')}
          aria-label={t('single.title')}
          leading={<Globe />}
          wrapperClassName="flex-1"
          className="font-mono"
          autoFocus
        />
        <Button type="submit" variant="primary" disabled={busy || !input.trim()}>
          {busy ? <Spinner /> : <Search />}
          {t('single.lookup')}
        </Button>
      </form>
      {error ? (
        <p className="text-[13px] text-danger">{error}</p>
      ) : current ? (
        <ResultCard lookup={current.lookup} now={current.at} />
      ) : (
        <Empty icon={<Globe />} title={t('single.empty')} description={t('single.hint')} />
      )}
    </Panel>
  )
}

interface Row extends PlanItem {
  state: JobState | null
}

function outcomeLabel(t: ReturnType<typeof usePlugin>['t'], lookup: Lookup) {
  return t(`outcome.${lookup.result.kind}`)
}

function Batch({ rdap }: { rdap: ReturnType<typeof useRdap> }) {
  const { t, errorMessage } = usePlugin()
  const date = useDate()
  const [input, setInput] = useState('')
  const [rows, setRows] = useState<Row[]>([])
  const [running, setRunning] = useState(false)
  const [duplicates, setDuplicates] = useState(0)
  const [now, setNow] = useState(() => Date.now())
  const controller = useRef<AbortController | null>(null)

  const update = (domain: string, state: JobState) => setRows((prev) => prev.map((row) => (row.domain === domain ? { ...row, state } : row)))

  const start = async () => {
    if (running || !input.trim()) return
    setRunning(true)
    const abort = new AbortController()
    controller.current = abort
    try {
      const plan = await rdap.plan(input)
      setDuplicates(plan.duplicates)
      setRows(plan.items.map((item) => ({ ...item, state: null })))
      const queued = plan.items.filter((item): item is PlanItem & { domain: string; host: string } => item.domain !== null && item.host !== null)
      await runQueue(
        queued.map(({ domain, host: lane }) => ({ domain, host: lane })),
        {
          ...DEFAULT_QUEUE,
          signal: abort.signal,
          // 批量查询只查注册局，减少对注册商服务器的请求
          lookup: async (domain) => (await rdap.lookup(domain, { followRegistrar: false })).lookup,
          onChange: update,
        },
      )
    } catch (reason) {
      toast.error(errorMessage(reason))
    } finally {
      setNow(Date.now())
      setRunning(false)
      controller.current = null
    }
  }

  const stop = () => controller.current?.abort()

  const done = rows.filter((row) => row.state?.status === 'done' || row.state?.status === 'failed' || row.error).length
  const exportRows = () => [
    [t('table.domain'), t('table.result'), t('table.registrar'), t('table.expiration'), t('table.daysLeft'), t('table.status'), t('table.error')],
    ...rows.map((row) => {
      const lookup = row.state?.status === 'done' ? row.state.lookup : null
      const info = lookup?.result.kind === 'found' ? lookup.result.info : null
      const state = info ? expiry(info.events.expiration, now) : null
      const error = row.error ? errorMessage({ code: row.error, params: { input: row.input } }) : row.state?.status === 'failed' ? errorMessage(row.state.error) : ''
      return [
        row.unicode ?? row.domain ?? row.input,
        lookup ? outcomeLabel(t, lookup) : '',
        info?.registrar?.name ?? '',
        info?.events.expiration ?? '',
        state?.kind === 'active' ? state.days : state?.kind === 'expired' ? -state.days : '',
        info?.statuses.join('; ') ?? '',
        error,
      ]
    }),
  ]

  const exportCsv = async (target: 'copy' | 'save') => {
    try {
      const text = toCsv(exportRows())
      if (target === 'copy') {
        await host.clipboard.writeText(text)
        toast.success(t('batch.copied'))
        return
      }
      const path = await host.dialog.saveFile('domains.csv', [{ name: 'CSV', extensions: ['csv'] }])
      if (!path) return
      await host.fs.writeText(path, `\uFEFF${text}`)
      toast.success(t('batch.saved'))
    } catch (reason) {
      toast.error(errorMessage(reason))
    }
  }

  const stateCell = (row: Row) => {
    if (row.error) return <span className="text-danger">{errorMessage({ code: row.error, params: { input: row.input } })}</span>
    const state = row.state
    if (!state || state.status === 'pending') return <span className="text-fg-subtle">{t('batch.pending')}</span>
    if (state.status === 'running') return <span className="inline-flex items-center gap-1 text-fg-muted"><Spinner className="size-3" />{t('batch.running')}</span>
    if (state.status === 'waiting') return <span className="text-warning">{t('batch.waiting', { seconds: Math.max(1, Math.ceil(state.delay / 1000)), attempt: state.attempt })}</span>
    if (state.status === 'failed') return <span className="text-danger">{errorMessage(state.error)}</span>
    const result = state.lookup.result
    return <Badge variant={result.kind === 'found' ? 'success' : result.kind === 'notFound' ? 'info' : 'warning'}>{outcomeLabel(t, state.lookup)}</Badge>
  }

  return (
    <div className="grid h-full min-h-0 grid-cols-[minmax(240px,0.6fr)_minmax(0,1.4fr)] gap-3">
      <Panel
        icon={<ListChecks />}
        title={t('batch.input')}
        actions={
          running ? (
            <Button size="sm" onClick={stop}>
              <Square />
              {t('batch.stop')}
            </Button>
          ) : (
            <Button size="sm" variant="primary" disabled={!input.trim()} onClick={() => void start()}>
              <Play />
              {t('batch.start')}
            </Button>
          )
        }
        footer={<span>{t('batch.hint')}</span>}
      >
        <CodeEditor value={input} onChange={setInput} language="text" placeholder={t('batch.placeholder')} aria-label={t('batch.input')} />
      </Panel>
      <Panel
        icon={<Globe />}
        title={t('batch.result')}
        extra={
          rows.length > 0 && (
            <span className="flex items-center gap-1.5">
              <Badge>{t('batch.progress', { done, total: rows.length })}</Badge>
              {duplicates > 0 && <Badge>{t('batch.duplicates', { count: duplicates })}</Badge>}
            </span>
          )
        }
        actions={
          <DropdownMenu
            trigger={
              <Button size="sm" disabled={rows.length === 0 || running}>
                <Download />
                {t('batch.export')}
                <ChevronDown />
              </Button>
            }
            items={[
              { key: 'copy', label: t('batch.copyCsv'), onSelect: () => void exportCsv('copy') },
              { key: 'save', label: t('batch.saveCsv'), onSelect: () => void exportCsv('save') },
            ]}
          />
        }
        bodyClassName="overflow-auto"
      >
        {rows.length === 0 ? (
          <Empty icon={<ListChecks />} title={t('batch.empty')} description={t('batch.emptyHint')} />
        ) : (
          <table className="w-full border-collapse text-xs">
            <thead className="sticky top-0 bg-surface-2 text-fg-muted">
              <tr>
                <th className="px-2 py-1.5 text-left font-medium">{t('table.domain')}</th>
                <th className="px-2 py-1.5 text-left font-medium">{t('table.result')}</th>
                <th className="px-2 py-1.5 text-left font-medium">{t('table.registrar')}</th>
                <th className="px-2 py-1.5 text-left font-medium">{t('table.expiration')}</th>
              </tr>
            </thead>
            <tbody>
              {rows.map((row, index) => {
                const lookup = row.state?.status === 'done' ? row.state.lookup : null
                const info = lookup?.result.kind === 'found' ? lookup.result.info : null
                return (
                  <tr key={`${row.input}-${index}`} className="border-t border-border align-top">
                    <td className="px-2 py-1.5 font-mono text-fg" data-selectable>
                      {row.unicode ?? row.domain ?? row.input}
                    </td>
                    <td className="px-2 py-1.5">{stateCell(row)}</td>
                    <td className="px-2 py-1.5 text-fg">{info?.registrar?.name ?? ''}</td>
                    <td className="px-2 py-1.5 text-fg">
                      {info && (
                        <span className="inline-flex flex-wrap items-center gap-1.5">
                          {date(info.events.expiration)}
                          <ExpiryBadge expiration={info.events.expiration} now={now} />
                        </span>
                      )}
                    </td>
                  </tr>
                )
              })}
            </tbody>
          </table>
        )}
      </Panel>
    </div>
  )
}

function DomainLookupTool() {
  const { t } = usePlugin()
  const date = useDate()
  const rdap = useRdap()
  const [tab, setTab] = useState<Tab>('single')
  return (
    <div className="flex h-full min-h-0 flex-col gap-3">
      <div className="flex flex-wrap items-center gap-3">
        <Tabs<Tab>
          value={tab}
          onValueChange={setTab}
          aria-label={t('name')}
          items={[
            { value: 'single', label: t('tabs.single'), icon: <Search /> },
            { value: 'batch', label: t('tabs.batch'), icon: <ListChecks /> },
          ]}
        />
        {rdap.bootstrap?.publication && <span className="ml-auto text-xs text-fg-subtle">{t('bootstrap.published', { date: date(rdap.bootstrap.publication) })}</span>}
      </div>
      <div className="min-h-0 flex-1">
        <div className="h-full" hidden={tab !== 'single'}>
          <Single rdap={rdap} />
        </div>
        <div className="h-full" hidden={tab !== 'batch'}>
          <Batch rdap={rdap} />
        </div>
      </div>
    </div>
  )
}

export default DomainLookupTool
