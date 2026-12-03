import { useState } from 'react'
import { Button, Empty, Spinner } from '@toolforge/ui'
import { CopyButton, useDebouncedCall, usePlugin } from '@toolforge/plugin-ui-sdk'
import { Languages } from 'lucide-react'

interface ConvertOut {
  result: string
  regionalHits: number
  charHits: number
  direction: string
}

const DIRECTIONS: { value: 's2t' | 't2s' | 'cn2tw' | 'tw2cn'; labelKey: string }[] = [
  { value: 's2t', labelKey: 'convert.s2t' },
  { value: 't2s', labelKey: 'convert.t2s' },
  { value: 'cn2tw', labelKey: 'convert.cn2tw' },
  { value: 'tw2cn', labelKey: 'convert.tw2cn' },
]

export function ConvertView({ input }: { input: string }) {
  const { t, errorMessage } = usePlugin()
  const [direction, setDirection] = useState<'s2t' | 't2s' | 'cn2tw' | 'tw2cn'>('s2t')
  const converted = useDebouncedCall<ConvertOut>(
    input.trim() ? 'convert' : null,
    { text: input, direction },
    [input, direction],
  )

  return (
    <div className="flex h-full min-h-0 flex-col gap-2">
      <div className="flex flex-wrap gap-1.5">
        {DIRECTIONS.map((option) => (
          <Button
            key={option.value}
            size="sm"
            variant={direction === option.value ? 'primary' : 'secondary'}
            onClick={() => setDirection(option.value)}
          >
            <Languages />
            {t(option.labelKey)}
          </Button>
        ))}
      </div>
      {converted.error ? (
        <p className="text-xs text-danger">{errorMessage(converted.error)}</p>
      ) : converted.result ? (
        <>
          <div className="flex items-center justify-between">
            <p className="text-xs text-fg-muted">
              {t('ui.hits', { count: converted.result.regionalHits + converted.result.charHits })}
            </p>
            <CopyButton text={converted.result.result} />
          </div>
          <pre className="min-h-0 flex-1 overflow-auto whitespace-pre-wrap rounded-control bg-surface-2 p-2 text-sm text-fg">
            {converted.result.result}
          </pre>
          <p className="text-[11px] text-fg-subtle">{t('ui.corpusNote')}</p>
        </>
      ) : (
        <Empty icon={<Languages />} title={t('ui.result')} />
      )}
      {converted.pending && <Spinner className="absolute right-3 top-3 size-3.5" />}
    </div>
  )
}
