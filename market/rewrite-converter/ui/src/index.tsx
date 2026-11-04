import { useState } from 'react'
import { Badge, Button, Panel, SegmentedControl, Spinner } from '@toolforge/ui'
import { useDebouncedCall, usePlugin } from '@toolforge/plugin-ui-sdk'
import { ArrowRightLeft, Copy } from 'lucide-react'

interface Rule {
  sourceLine: string
  converted: string
  notes: string[]
}
interface ConvertOut {
  target: string
  rules: Rule[]
  unsupported: string[]
}

const SAMPLE_APACHE = 'RewriteRule ^blog/(.*)$ /index.php?p=$1 [L]\nRewriteRule ^old$ /new [R=301,L]' // tf-allow: 示例输入

export default function RewriteConverter() {
  const { t, errorMessage } = usePlugin()
  const [source, setSource] = useState<'apache' | 'nginx'>('apache')
  const [rules, setRules] = useState(SAMPLE_APACHE) // tf-allow: 默认值
  const convert = useDebouncedCall<ConvertOut>(rules.trim() ? 'convert' : null, { source, rules }, [source, rules])
  const [copied, setCopied] = useState(false)

  const copy = () => {
    if (!convert.result) return
    void navigator.clipboard.writeText(convert.result.rules.map((rule) => rule.converted).join('\n'))
    setCopied(true)
    setTimeout(() => setCopied(false), 1500)
  }

  return (
    <div className="flex h-full min-h-0 flex-col gap-3">
      <SegmentedControl
        value={source}
        onValueChange={setSource}
        aria-label={t('api.convert.source')}
        options={[
          { value: 'apache', label: '→ nginx' },
          { value: 'nginx', label: '→ apache' },
        ]}
      />
      <Panel icon={<ArrowRightLeft />} title={t('ui.input')} bodyClassName="p-3">
        <textarea
          value={rules}
          onChange={(event) => setRules(event.target.value)}
          spellCheck={false}
          aria-label={t('api.convert.rules')}
          className="h-24 w-full resize-none rounded-control border border-border bg-surface p-2 font-mono text-[11px] text-fg outline-none focus-visible:ring-2 focus-visible:ring-ring"
        />
      </Panel>
      <Panel
        icon={<ArrowRightLeft />}
        title={t('ui.result', { target: convert.result?.target ?? '—' })}
        className="min-h-0 flex-1"
        bodyClassName="min-h-0 overflow-auto space-y-2 p-3"
        extra={convert.pending && <Spinner className="size-3.5" />}
      >
        {convert.error ? (
          <p className="text-xs text-danger">{errorMessage(convert.error)}</p>
        ) : (
          convert.result && (
            <>
              <Button size="sm" variant="secondary" onClick={copy}>
                <Copy className="size-3.5" />
                {copied ? t('copied') : t('ui.copy')}
              </Button>
              {convert.result.rules.map((rule, index) => (
                <div key={index} className="rounded-control border border-border p-2">
                  <p className="truncate font-mono text-[11px] text-fg-subtle">{rule.sourceLine}</p>
                  <p className="font-mono text-xs text-fg">{rule.converted}</p>
                  {rule.notes.map((note) => (
                    <Badge key={note} variant="warning" className="mt-1">{t(`notes.${note}`)}</Badge>
                  ))}
                </div>
              ))}
              {convert.result.unsupported.length > 0 && (
                <div className="rounded-control bg-warning-soft p-2 text-[11px] text-warning">
                  {convert.result.unsupported.map((item) => <p key={item}>{item}</p>)}
                </div>
              )}
            </>
          )
        )}
      </Panel>
    </div>
  )
}
