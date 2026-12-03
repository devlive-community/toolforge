import { useState } from 'react'
import { Badge, Panel, Spinner } from '@toolforge/ui'
import { useDebouncedCall, usePlugin } from '@toolforge/plugin-ui-sdk'
import { FileSearch } from 'lucide-react'

interface TopEntry {
  key: string
  count: number
}
interface ParseOut {
  parsed: number
  skipped: number
  statusCounts: TopEntry[]
  topIps: TopEntry[]
  topUrls: TopEntry[]
  topUas: TopEntry[]
  perMinute: { minute: string; requests: number }[]
  slowRequests: { line: number; ip: string; url: string; requestTime: number }[]
  totalBytes: number
  statusClasses: TopEntry[]
}

const SAMPLE = '10.0.0.1 - - [10/Oct/2026:12:34:01 +0800] "GET /index.html HTTP/1.1" 200 1234 "-" "Mozilla/5.0" 0.05\n' // tf-allow: 示例输入

export default function NginxLogAnalyzer() {
  const { t, errorMessage } = usePlugin()
  const [log, setLog] = useState(SAMPLE) // tf-allow: 默认值
  const [slow, setSlow] = useState(1) // tf-allow: 默认值
  const analyze = useDebouncedCall<ParseOut>(log.trim() ? 'analyze' : null, { log, slowSeconds: slow }, [log, slow])

  return (
    <div className="flex h-full min-h-0 flex-col gap-3">
      <Panel icon={<FileSearch />} title={t('ui.input')} bodyClassName="space-y-2 p-3">
        <textarea
          value={log}
          onChange={(event) => setLog(event.target.value)}
          spellCheck={false}
          aria-label={t('ui.input')}
          className="h-24 w-full resize-none rounded-control border border-border bg-surface p-2 font-mono text-[11px] text-fg outline-none focus-visible:ring-2 focus-visible:ring-ring"
        />
        <label className="flex items-center gap-2 text-xs text-fg-muted">
          {t('api.analyze.slowSeconds')}
          <input type="range" min={0} max={10} step={0.5} value={slow} onChange={(event) => setSlow(Number(event.target.value))} className="min-w-0 flex-1 accent-primary" aria-label={t('api.analyze.slowSeconds')} />
          <span className="w-10 text-right tabular-nums">{t('slow.time', { value: slow })}</span>
        </label>
      </Panel>
      <Panel icon={<FileSearch />} title={t('sections.status')} className="min-h-0 flex-1" bodyClassName="min-h-0 overflow-auto space-y-2 p-3" extra={analyze.pending && <Spinner className="size-3.5" />}>
        {analyze.error ? (
          <p className="text-xs text-danger">{errorMessage(analyze.error)}</p>
        ) : (
          analyze.result && (
            <>
              <p className="text-xs text-fg-muted">
                {t('ui.parsed', { count: analyze.result.parsed })} · {t('ui.skipped', { count: analyze.result.skipped })}
              </p>
              <div className="flex flex-wrap gap-1.5">
                {analyze.result.statusCounts.map((entry) => (
                  <Badge key={entry.key} variant={entry.key.startsWith('2') ? 'success' : entry.key.startsWith('5') ? 'danger' : 'neutral'}>
                    {entry.key}: {entry.count}
                  </Badge>
                ))}
              </div>
              {[{ title: t('sections.ips'), entries: analyze.result.topIps }, { title: t('sections.urls'), entries: analyze.result.topUrls }, { title: t('sections.uas'), entries: analyze.result.topUas }].map((section) => (
                <div key={section.title}>
                  <p className="text-xs font-medium text-fg-muted">{section.title}</p>
                  {section.entries.map((entry) => (
                    <p key={entry.key} className="truncate text-xs">
                      <span className="font-mono text-fg">{entry.key}</span>
                      <span className="ml-2 text-fg-subtle tabular-nums">{entry.count}</span>
                    </p>
                  ))}
                </div>
              ))}
              {analyze.result.slowRequests.length > 0 && (
                <div>
                  <p className="text-xs font-medium text-fg-muted">{t('sections.slow')}</p>
                  {analyze.result.slowRequests.map((entry) => (
                    <p key={entry.line} className="truncate text-xs text-warning">
                      {t('slow.entry', { line: entry.line, url: entry.url, time: entry.requestTime })}
                    </p>
                  ))}
                </div>
              )}
            </>
          )
        )}
      </Panel>
    </div>
  )
}
