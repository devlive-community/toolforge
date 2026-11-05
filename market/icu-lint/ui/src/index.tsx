import { useState } from 'react'
import { Badge, Input, Panel, Spinner } from '@toolforge/ui'
import { useDebouncedCall, usePlugin } from '@toolforge/plugin-ui-sdk'
import { SpellCheck } from 'lucide-react'

interface Issue {
  rule: string
  position: number
  detail: string
}
interface LintOut {
  valid: boolean
  issues: Issue[]
  args: string[]
  branches: string[]
  unsupportedFeatures: string[]
}

const SAMPLES = [
  '{count, plural, =0 {无项目} one {# 个项目} other {# 个项目}}',
  '{gender, select, male {他} female {她}}',
  '欢迎, {name}!',
] // tf-allow: 示例输入

interface PreviewOut {
  output: string
  used: string[]
  missing: string[]
}

export default function IcuLint() {
  const { t, errorMessage } = usePlugin()
  const [message, setMessage] = useState(SAMPLES[0]) // tf-allow: 默认值
  const [sampleText, setSampleText] = useState('') // tf-allow: 默认值
  const lint = useDebouncedCall<LintOut>(message.trim() ? 'check' : null, { message }, [message])
  const samples = sampleText.split('\n').map((line) => line.trim()).filter((line) => line.includes('='))
  const previewed = useDebouncedCall<PreviewOut>(
    message.trim() ? 'preview' : null,
    { message, sample: samples },
    [message, sampleText],
  )

  return (
    <div className="flex h-full min-h-0 flex-col gap-3">
      <Panel icon={<SpellCheck />} title={t('ui.input')} bodyClassName="space-y-2 p-3">
        <textarea
          value={message}
          onChange={(event) => setMessage(event.target.value)}
          spellCheck={false}
          aria-label={t('api.check.message')}
          className="h-24 w-full resize-none rounded-control border border-border bg-surface p-2 font-mono text-xs text-fg outline-none focus-visible:ring-2 focus-visible:ring-ring"
        />
        <div className="flex flex-wrap gap-1.5">
          {SAMPLES.map((sample, index) => (
            <button
              key={index}
              type="button"
              onClick={() => setMessage(sample)}
              className="max-w-full truncate rounded-full border border-border bg-surface-2 px-2 py-0.5 font-mono text-[11px] text-fg-muted hover:text-fg"
            >
              {sample}
            </button>
          ))}
        </div>
        <Input
          value={sampleText}
          onChange={(event) => setSampleText(event.target.value)}
          placeholder={t('ui.sample')}
          aria-label={t('ui.sample')}
          className="font-mono"
        />
      </Panel>
      <Panel
        icon={<SpellCheck />}
        title={lint.result ? (lint.result.valid ? t('ui.valid') : t('ui.invalid', { count: lint.result.issues.length })) : t('ui.input')}
        className="min-h-0 flex-1"
        bodyClassName="min-h-0 overflow-auto space-y-2 p-3"
        extra={lint.pending && <Spinner className="size-3.5" />}
      >
        {previewed.result && (
          <div className="rounded-control bg-surface-2 p-2">
            <p className="text-xs font-medium text-fg-muted">{t('ui.previewTitle')}</p>
            <p className="mt-1 text-sm text-fg">{previewed.result.output}</p>
            <div className="mt-1 flex flex-wrap gap-1.5">
              {previewed.result.used.map((branch) => (
                <Badge key={branch} variant="success">{branch}</Badge>
              ))}
              {previewed.result.missing.map((name) => (
                <Badge key={name} variant="warning">{name}</Badge>
              ))}
            </div>
          </div>
        )}
        {lint.error ? (
          <p className="text-xs text-danger">{errorMessage(lint.error)}</p>
        ) : (
          lint.result && (
            <>
              {lint.result.issues.map((issue, index) => (
                <div key={index} className="border-t border-border py-1.5 first:border-t-0 first:pt-0">
                  <p className="flex items-center gap-2">
                    <Badge variant="danger">{t(`rules.${issue.rule}`)}</Badge>
                    <span className="text-[11px] text-fg-subtle tabular-nums">{t('ui.position')}: {issue.position}</span>
                  </p>
                  <p className="mt-0.5 text-[11px] text-fg-muted">{issue.detail}</p>
                </div>
              ))}
              {lint.result.args.length > 0 && (
                <div>
                  <p className="text-xs font-medium text-fg-muted">{t('ui.args')}</p>
                  <div className="mt-1 flex flex-wrap gap-1.5">
                    {lint.result.args.map((arg) => (
                      <Badge key={arg} variant="info">{arg}</Badge>
                    ))}
                  </div>
                </div>
              )}
              {lint.result.branches.length > 0 && (
                <div>
                  <p className="text-xs font-medium text-fg-muted">{t('ui.branches')}</p>
                  <div className="mt-1 flex flex-wrap gap-1.5">
                    {lint.result.branches.map((branch) => (
                      <Badge key={branch}>{branch}</Badge>
                    ))}
                  </div>
                </div>
              )}
              {lint.result.unsupportedFeatures.length > 0 && (
                <div>
                  <p className="text-xs font-medium text-fg-muted">{t('ui.unsupported')}</p>
                  <div className="mt-1 flex flex-wrap gap-1.5">
                    {lint.result.unsupportedFeatures.map((feature) => (
                      <Badge key={feature} variant="warning">{feature}</Badge>
                    ))}
                  </div>
                </div>
              )}
            </>
          )
        )}
      </Panel>
    </div>
  )
}
