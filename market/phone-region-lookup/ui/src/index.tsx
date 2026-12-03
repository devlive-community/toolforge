import { useState } from 'react'
import { Badge, Panel, Spinner } from '@toolforge/ui'
import { useDebouncedCall, usePlugin } from '@toolforge/plugin-ui-sdk'
import { Smartphone } from 'lucide-react'

interface Entry {
  input: string
  normalized: string
  valid: boolean
  reason?: string | null
  prefix: string
  province: string
  city: string
  carrier: string
  cardType: string
  source: string
}
interface LookupOut {
  entries: Entry[]
  total: number
  valid: number
  invalid: number
  duplicates: number
  corpus: number
}

const SAMPLE = `13800141234
186 2100 1234
+8618917005678
15912345678
12345` // tf-allow: 示例输入

export default function PhoneRegionLookup() {
  const { t, errorMessage } = usePlugin()
  const [text, setText] = useState(SAMPLE) // tf-allow: 默认值
  const lookup = useDebouncedCall<LookupOut>(
    text.trim() ? 'lookup' : null,
    { phones: text.split('\n').map((line) => line.trim()).filter(Boolean) },
    [text],
  )

  return (
    <div className="flex h-full min-h-0 flex-col gap-3">
      <Panel icon={<Smartphone />} title={t('ui.input')} bodyClassName="p-3">
        <textarea
          value={text}
          onChange={(event) => setText(event.target.value)}
          spellCheck={false}
          aria-label={t('ui.input')}
          className="h-28 w-full resize-none rounded-control border border-border bg-surface p-2 font-mono text-xs text-fg outline-none focus-visible:ring-2 focus-visible:ring-ring"
        />
      </Panel>
      <Panel
        icon={<Smartphone />}
        title={lookup.result ? `${t('ui.result', { count: lookup.result.total })} · ${t('ui.valid', { count: lookup.result.valid })} · ${t('ui.invalid', { count: lookup.result.invalid })} · ${t('ui.duplicates', { count: lookup.result.duplicates })}` : t('ui.lookup')}
        className="min-h-0 flex-1"
        bodyClassName="min-h-0 overflow-auto space-y-1.5 p-3"
        extra={lookup.pending && <Spinner className="size-3.5" />}
      >
        {lookup.error ? (
          <p className="text-xs text-danger">{errorMessage(lookup.error)}</p>
        ) : (
          lookup.result?.entries.map((entry) => (
            <div key={`${entry.input}-${entry.normalized}`} className="border-t border-border py-1.5 first:border-t-0 first:pt-0">
              <p className="flex items-center gap-2">
                <Badge variant={entry.valid ? 'success' : 'danger'}>{entry.valid ? entry.normalized : t(`reason.${entry.reason}`)}</Badge>
                {entry.valid && <Badge variant="primary">{entry.prefix}</Badge>}
                {entry.valid && entry.source === 'carrier' && <Badge>{t('ui.carrierOnly')}</Badge>}
              </p>
              {entry.valid && (
                <p className="mt-0.5 text-xs text-fg-muted">
                  {entry.province} · {entry.city} · {entry.carrier} · {entry.cardType}
                </p>
              )}
            </div>
          ))
        )}
        {lookup.result && (
          <p className="text-[11px] text-fg-subtle">{t('ui.corpusNote', { count: lookup.result.corpus })}</p>
        )}
      </Panel>
    </div>
  )
}
