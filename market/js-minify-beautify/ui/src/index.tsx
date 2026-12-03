import { useState } from 'react'
import { Input, Panel, Spinner, Switch } from '@toolforge/ui'
import { CopyButton, useDebouncedCall, usePlugin } from '@toolforge/plugin-ui-sdk'
import { Code2 } from 'lucide-react'

interface ProcessOut {
  mode: string
  output: string
  originalSize: number
  newSize: number
  ratio: number
}

const SAMPLE = `// 计算面积
function area(w, h) {
  const result = w * h;  // 宽 × 高
  return result;
}
const msg = \`面积: \${area(3, 4)}\`;` // tf-allow: 示例输入

export default function JsMinifyBeautify() {
  const { t, errorMessage } = usePlugin()
  const [source, setSource] = useState(SAMPLE) // tf-allow: 默认值
  const [mode, setMode] = useState<'minify' | 'beautify'>('minify')
  const [indent, setIndent] = useState(2) // tf-allow: 默认值
  const [removeComments, setRemoveComments] = useState(false)
  const processed = useDebouncedCall<ProcessOut>(
    source.trim() ? 'process' : null,
    { source, mode, indent, removeComments },
    [source, mode, indent, removeComments],
  )

  return (
    <div className="flex h-full min-h-0 flex-col gap-3">
      <Panel icon={<Code2 />} title={t('ui.input')} bodyClassName="space-y-2 p-3">
        <div className="flex flex-wrap items-center gap-2">
          {(['minify', 'beautify'] as const).map((option) => (
            <button
              key={option}
              type="button"
              onClick={() => setMode(option)}
              className={
                mode === option
                  ? 'rounded-full bg-primary-soft px-3 py-1 text-xs font-medium text-primary-fg'
                  : 'rounded-full border border-border px-3 py-1 text-xs text-fg-muted hover:text-fg'
              }
            >
              {t(`ui.${option}`)}
            </button>
          ))}
          {mode === 'beautify' && (
            <>
              <label className="flex items-center gap-1.5 text-xs text-fg-muted">
                {t('ui.indent')}
                <Input
                  type="number"
                  min={1}
                  max={8}
                  value={indent}
                  onChange={(event) => setIndent(Number(event.target.value))}
                  aria-label={t('ui.indent')}
                  className="w-16"
                />
              </label>
              <label className="flex items-center gap-1.5 text-xs text-fg-muted">
                <Switch checked={removeComments} onCheckedChange={setRemoveComments} aria-label={t('ui.removeComments')} />
                {t('ui.removeComments')}
              </label>
            </>
          )}
        </div>
        <textarea
          value={source}
          onChange={(event) => setSource(event.target.value)}
          spellCheck={false}
          aria-label={t('ui.input')}
          className="h-36 w-full resize-none rounded-control border border-border bg-surface p-2 font-mono text-[11px] text-fg outline-none focus-visible:ring-2 focus-visible:ring-ring"
        />
      </Panel>
      <Panel
        icon={<Code2 />}
        title={processed.result ? t('ui.stats', { original: processed.result.originalSize, result: processed.result.newSize, ratio: processed.result.ratio.toFixed(0) }) : t('ui.process')}
        className="min-h-0 flex-1"
        bodyClassName="min-h-0 overflow-auto space-y-2 p-3"
        extra={processed.pending && <Spinner className="size-3.5" />}
      >
        {processed.error ? (
          <p className="text-xs text-danger">{errorMessage(processed.error)}</p>
        ) : (
          processed.result && (
            <>
              <div className="flex justify-end">
                <CopyButton text={processed.result.output} label={t('ui.copy')} />
              </div>
              <pre className="max-h-full overflow-auto rounded-control bg-surface-2 p-2 font-mono text-[11px] text-fg">{processed.result.output}</pre>
            </>
          )
        )}
      </Panel>
    </div>
  )
}
