import { useState } from 'react'
import { Button, Input, Panel, Spinner } from '@toolforge/ui'
import { useDebouncedCall, usePlugin } from '@toolforge/plugin-ui-sdk'
import { BarChart3, Download } from 'lucide-react'

interface Gram {
  phrase: string
  count: number
  density: number
}
interface TargetHit {
  keyword: string
  count: number
  density: number
  firstPosition: number
}
interface AnalyzeOut {
  totalTokens: number
  unigrams: Gram[]
  bigrams: Gram[]
  trigrams: Gram[]
  targetHits: TargetHit[]
}

const SAMPLE = 'The quick brown fox jumps over the lazy dog. The fox is quick and the dog is happy.' // tf-allow: 示例输入

export default function KeywordDensity() {
  const { t, errorMessage } = usePlugin()
  const [text, setText] = useState(SAMPLE) // tf-allow: 默认值
  const [maxGram, setMaxGram] = useState(2) // tf-allow: 默认值
  const [targets, setTargets] = useState('') // tf-allow: 默认值
  const analyze = useDebouncedCall<AnalyzeOut>(
    text.trim() ? 'analyze' : null,
    { text, maxGram, targets: targets.trim() || undefined },
    [text, maxGram, targets],
  )

  const exportCsv = () => {
    if (!analyze.result) return
    const rows = [['phrase', 'count', 'density']]
    for (const gram of [...analyze.result.unigrams, ...analyze.result.bigrams, ...analyze.result.trigrams]) {
      rows.push([gram.phrase, String(gram.count), String(gram.density)])
    }
    const blob = new Blob([rows.map((row) => row.join(',')).join('\n')], { type: 'text/csv' })
    const url = URL.createObjectURL(blob)
    const anchor = document.createElement('a')
    anchor.href = url
    anchor.download = 'keyword-density.csv'
    anchor.click()
    URL.revokeObjectURL(url)
  }

  return (
    <div className="flex h-full min-h-0 flex-col gap-3 overflow-auto">
      <Panel icon={<BarChart3 />} title={t('ui.input')} bodyClassName="space-y-2 p-3">
        <textarea
          value={text}
          onChange={(event) => setText(event.target.value)}
          aria-label={t('api.analyze.text')}
          className="h-24 w-full resize-none rounded-control border border-border bg-surface p-2 text-xs text-fg outline-none focus-visible:ring-2 focus-visible:ring-ring"
        />
        <div className="flex items-center gap-2">
          <label className="flex items-center gap-1.5 text-xs text-fg-muted">
            {t('api.analyze.maxGram')}
            <input type="range" min={1} max={3} value={maxGram} onChange={(event) => setMaxGram(Number(event.target.value))} className="accent-primary" aria-label={t('api.analyze.maxGram')} />
            <span className="w-3 tabular-nums">{maxGram}</span>
          </label>
          <Input value={targets} onChange={(event) => setTargets(event.target.value)} placeholder={t('api.analyze.targets')} aria-label={t('api.analyze.targets')} wrapperClassName="min-w-0 flex-1" />
        </div>
        {analyze.result && (
          <p className="text-[11px] text-fg-subtle">{t('ui.tokens', { count: analyze.result.totalTokens })}</p>
        )}
      </Panel>
      <Panel icon={<BarChart3 />} title={t('ui.table')} className="min-h-0 flex-1" bodyClassName="min-h-0 overflow-auto space-y-2 p-3" extra={analyze.pending && <Spinner className="size-3.5" />}>
        {analyze.error ? (
          <p className="text-xs text-danger">{errorMessage(analyze.error)}</p>
        ) : (
          analyze.result && (
            <>
              {analyze.result.targetHits.length > 0 && (
                <div>
                  <p className="text-xs font-medium text-fg-muted">{t('ui.targets')}</p>
                  {analyze.result.targetHits.map((hit) => (
                    <p key={hit.keyword} className="flex justify-between text-xs">
                      <span className="font-mono text-fg">{hit.keyword}</span>
                      <span className="text-fg-muted tabular-nums">{hit.count} ({hit.density}%)</span>
                    </p>
                  ))}
                </div>
              )}
              {[
                { title: t('ui.unigrams'), grams: analyze.result.unigrams },
                { title: t('ui.bigrams'), grams: analyze.result.bigrams },
                { title: t('ui.trigrams'), grams: analyze.result.trigrams },
              ].map((section) =>
                section.grams.length > 0 ? (
                  <div key={section.title}>
                    <p className="text-xs font-medium text-fg-muted">{section.title}</p>
                    {section.grams.map((gram) => (
                      <p key={gram.phrase} className="flex justify-between text-xs">
                        <span className="truncate font-mono text-fg">{gram.phrase}</span>
                        <span className="shrink-0 text-fg-muted tabular-nums">{gram.count} ({gram.density}%)</span>
                      </p>
                    ))}
                  </div>
                ) : null,
              )}
              <Button size="sm" variant="secondary" onClick={exportCsv}>
                <Download className="size-3.5" />
                {t('ui.csv')}
              </Button>
            </>
          )
        )}
      </Panel>
    </div>
  )
}
