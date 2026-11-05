import { useState } from 'react'
import { Badge, Panel, Spinner } from '@toolforge/ui'
import { useDebouncedCall, usePlugin } from '@toolforge/plugin-ui-sdk'
import { MapPin } from 'lucide-react'

interface Entry {
  input: string
  province: string
  city: string
  district: string
  street: string
  detail: string
  matched: boolean
  unmatched: string
}
interface ParseOut {
  entries: Entry[]
  total: number
  matched: number
  corpus: number
}

const SAMPLE = `北京市朝阳区望京街道阜通东大街6号
广东广州天河珠江新城华夏路10号
浙江杭州西湖区转塘街道美院南路
上海市浦东新区世纪大道100号
中关村大街27号` // tf-allow: 示例输入

export default function AddressParser() {
  const { t, errorMessage } = usePlugin()
  const [text, setText] = useState(SAMPLE) // tf-allow: 默认值
  const parsed = useDebouncedCall<ParseOut>(
    text.trim() ? 'parse' : null,
    { addresses: text.split('\n').map((line) => line.trim()).filter(Boolean) },
    [text],
  )

  const field = (label: string, value: string) =>
    value ? (
      <span className="mr-3 inline-block">
        <span className="text-fg-subtle">{label} </span>
        <span className="text-fg">{value}</span>
      </span>
    ) : null

  return (
    <div className="flex h-full min-h-0 flex-col gap-3">
      <Panel icon={<MapPin />} title={t('ui.input')} bodyClassName="p-3">
        <textarea
          value={text}
          onChange={(event) => setText(event.target.value)}
          aria-label={t('ui.input')}
          className="h-28 w-full resize-none rounded-control border border-border bg-surface p-2 text-xs text-fg outline-none focus-visible:ring-2 focus-visible:ring-ring"
        />
      </Panel>
      <Panel
        icon={<MapPin />}
        title={parsed.result ? `${t('ui.result', { count: parsed.result.total })} · ${t('ui.matched', { count: parsed.result.matched })}` : t('ui.parse')}
        className="min-h-0 flex-1"
        bodyClassName="min-h-0 overflow-auto space-y-1.5 p-3"
        extra={parsed.pending && <Spinner className="size-3.5" />}
      >
        {parsed.error ? (
          <p className="text-xs text-danger">{errorMessage(parsed.error)}</p>
        ) : (
          parsed.result?.entries.map((entry) => (
            <div key={entry.input} className="border-t border-border py-1.5 first:border-t-0 first:pt-0">
              <p className="flex items-center gap-2">
                <Badge variant={entry.matched ? 'success' : 'warning'}>{entry.matched ? t('ui.matchedOne') : t('ui.unmatchedOne')}</Badge>
                <span className="min-w-0 truncate text-[11px] text-fg-subtle">{entry.input}</span>
              </p>
              {entry.matched ? (
                <p className="mt-0.5 text-xs">
                  {field(t('ui.province'), entry.province)}
                  {field(t('ui.city'), entry.city)}
                  {field(t('ui.district'), entry.district)}
                  {field(t('ui.street'), entry.street)}
                  {field(t('ui.detail'), entry.detail)}
                </p>
              ) : (
                <p className="mt-0.5 text-xs text-fg-muted">
                  {t('ui.unmatched')}: {entry.unmatched}
                </p>
              )}
            </div>
          ))
        )}
        {parsed.result && (
          <p className="text-[11px] text-fg-subtle">{t('ui.corpusNote', { count: parsed.result.corpus })}</p>
        )}
      </Panel>
    </div>
  )
}
