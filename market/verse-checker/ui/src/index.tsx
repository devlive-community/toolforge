import { useState } from 'react'
import { Badge, Button, Panel, Spinner } from '@toolforge/ui'
import { usePlugin } from '@toolforge/plugin-ui-sdk'
import { Feather, Play } from 'lucide-react'

interface CharDiag {
  char: string
  position: number
  actual: string
  expected: string
  flexible: boolean
  ok: boolean
}
interface LineDiag {
  index: number
  template: string
  chars: CharDiag[]
  issues: string[]
}
interface CheckOut {
  form: string
  lines: LineDiag[]
  rhymes: [number, string][]
  issues: string[]
  corpus: string
}

const SAMPLE = '青山明月静\n落日下江流\n岸远云山冷\n孤舟万里流' // tf-allow: 示例输入

export default function VerseChecker() {
  const { call, t, errorMessage } = usePlugin()
  const [text, setText] = useState(SAMPLE) // tf-allow: 默认值
  const [form, setForm] = useState<'wujue' | 'qijue' | 'wulu' | 'qilu'>('wujue')
  const [start, setStart] = useState<'ping' | 'ze'>('ping')
  const [firstRhyme, setFirstRhyme] = useState(false)
  const [out, setOut] = useState<CheckOut | null>(null)
  const [pending, setPending] = useState(false)
  const [error, setError] = useState<unknown>(null)

  const expectedLines = form === 'wujue' || form === 'qijue' ? 4 : 8

  const run = async () => {
    const lines = text
      .split('\n')
      .map((line) => line.trim())
      .filter(Boolean)
    if (!lines.length || pending) return
    setPending(true)
    setError(null)
    try {
      setOut(await call<CheckOut>('check', { lines, form, start, firstRhyme }))
    } catch (caught) {
      setError(caught)
    } finally {
      setPending(false)
    }
  }

  return (
    <div className="flex h-full min-h-0 flex-col gap-3">
      <Panel icon={<Feather />} title={t('api.check.summary')} bodyClassName="space-y-2 p-3" extra={pending && <Spinner className="size-3.5" />}>
        <div className="flex flex-wrap items-center gap-1.5">
          {(['wujue', 'qijue', 'wulu', 'qilu'] as const).map((option) => (
            <button
              key={option}
              type="button"
              onClick={() => setForm(option)}
              className={
                form === option
                  ? 'rounded-full bg-primary-soft px-3 py-1 text-xs font-medium text-primary-fg'
                  : 'rounded-full border border-border px-3 py-1 text-xs text-fg-muted hover:text-fg'
              }
            >
              {t(`ui.${option}`)}
            </button>
          ))}
          <span className="mx-1 h-4 w-px bg-border" />
          {(['ping', 'ze'] as const).map((option) => (
            <button
              key={option}
              type="button"
              onClick={() => setStart(option)}
              className={
                start === option
                  ? 'rounded-full bg-primary-soft px-3 py-1 text-xs font-medium text-primary-fg'
                  : 'rounded-full border border-border px-3 py-1 text-xs text-fg-muted hover:text-fg'
              }
            >
              {t(`ui.${option}`)}
            </button>
          ))}
          <label className="flex items-center gap-1.5 text-xs text-fg-muted">
            <input type="checkbox" checked={firstRhyme} onChange={(event) => setFirstRhyme(event.target.checked)} className="accent-primary" />
            {t('ui.firstRhyme')}
          </label>
        </div>
        <textarea
          value={text}
          onChange={(event) => setText(event.target.value)}
          spellCheck={false}
          aria-label={t('api.check.lines')}
          placeholder={t('ui.lines')}
          className="h-28 w-full resize-none rounded-control border border-border bg-surface p-2 text-sm text-fg outline-none focus-visible:ring-2 focus-visible:ring-ring"
        />
        <Button size="sm" onClick={run} disabled={pending || !text.trim()}>
          <Play />
          {t('ui.check')}
        </Button>
        {error ? <p className="text-xs text-danger">{errorMessage(error)}</p> : null}
      </Panel>
      <Panel icon={<Feather />} title={out ? `${t(`ui.${out.form}`)} · ${out.lines.length}/${expectedLines}` : t('ui.check')} className="min-h-0 flex-1" bodyClassName="min-h-0 overflow-auto space-y-2 p-3">
        {out ? (
          <>
            {out.issues.length === 0 ? (
              <p className="text-xs text-success">{t('ui.ok')}</p>
            ) : (
              <div className="flex flex-wrap gap-1.5">
                {out.issues.map((issue) => (
                  <Badge key={issue} variant="warning">{t(`issue.${issue}`)}</Badge>
                ))}
              </div>
            )}
            {out.lines.map((line) => (
              <div key={line.index} className="border-t border-border py-1.5 first:border-t-0 first:pt-0">
                <p className="text-xs text-fg-muted">
                  {line.index + 1}. {line.template}
                </p>
                <p className="mt-1 flex flex-wrap gap-1">
                  {line.chars.map((diag) => (
                    <span
                      key={diag.position}
                      title={`${t('ui.actual')}: ${diag.actual === 'unknown' ? t('ui.unknown') : diag.actual} · ${t('ui.expected')}: ${diag.expected}`}
                      className={
                        diag.ok
                          ? 'inline-flex size-7 items-center justify-center rounded-control bg-surface-2 text-sm text-fg'
                          : 'inline-flex size-7 items-center justify-center rounded-control bg-danger-soft text-sm text-danger'
                      }
                    >
                      {diag.char}
                    </span>
                  ))}
                </p>
                {line.issues.length > 0 && (
                  <p className="mt-0.5 flex flex-wrap gap-1">
                    {line.issues.map((issue) => (
                      <Badge key={issue} variant="warning">{t(`issue.${issue}`)}</Badge>
                    ))}
                  </p>
                )}
              </div>
            ))}
            {out.rhymes.length > 0 && (
              <p className="text-xs text-fg-muted">
                {t('ui.rhymes')}: {out.rhymes.map(([lineIndex, group]) => `L${lineIndex + 1}=${group}`).join(' ')}
              </p>
            )}
            <p className="text-[11px] text-fg-subtle">{t('ui.corpusNote')}</p>
          </>
        ) : (
          <p className="text-xs text-fg-subtle">{t('ui.lines')}</p>
        )}
      </Panel>
    </div>
  )
}
