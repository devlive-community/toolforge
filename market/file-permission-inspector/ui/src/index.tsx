import { useState } from 'react'
import { Badge, Input, Panel, Spinner } from '@toolforge/ui'
import { useDebouncedCall, usePlugin } from '@toolforge/plugin-ui-sdk'
import { Lock } from 'lucide-react'

interface Triad {
  read: boolean
  write: boolean
  execute: boolean
}
interface PermOut {
  octal: string
  symbolic: string
  symbolicFull: string
  owner: Triad
  group: Triad
  other: Triad
  special: { setuid: boolean; setgid: boolean; sticky: boolean }
  risks: string[]
  suggestion: string
}

const EXAMPLES = ['644', '755', '4755', '1777', 'u=rwx,g=rx,o=r', 'a+x'] // tf-allow: 示例输入

export default function FilePermissionInspector() {
  const { t, errorMessage } = usePlugin()
  const [input, setInput] = useState('4755') // tf-allow: 默认值
  const converted = useDebouncedCall<PermOut>(input.trim() ? 'convert' : null, { input }, [input])

  const triadText = (label: string, triad: Triad) => (
    <p className="flex items-center justify-between border-t border-border py-1 text-xs">
      <span className="text-fg-muted">{label}</span>
      <span className="flex gap-1">
        <Badge variant={triad.read ? 'success' : 'neutral'}>{'r'}</Badge>
        <Badge variant={triad.write ? 'success' : 'neutral'}>{'w'}</Badge>
        <Badge variant={triad.execute ? 'success' : 'neutral'}>{'x'}</Badge>
      </span>
    </p>
  )

  return (
    <div className="flex h-full min-h-0 flex-col gap-3">
      <Panel icon={<Lock />} title={t('ui.input')} bodyClassName="space-y-2 p-3">
        <Input value={input} onChange={(event) => setInput(event.target.value)} aria-label={t('api.convert.input')} className="font-mono" />
        <div className="flex flex-wrap gap-1.5">
          {EXAMPLES.map((example) => (
            <button
              key={example}
              type="button"
              onClick={() => setInput(example)}
              className="rounded-full border border-border bg-surface-2 px-2 py-0.5 font-mono text-[11px] text-fg-muted hover:text-fg"
            >
              {example}
            </button>
          ))}
        </div>
      </Panel>
      <Panel icon={<Lock />} title={converted.result ? `${converted.result.octal} · ${converted.result.symbolic}` : t('ui.input')} className="min-h-0 flex-1" bodyClassName="min-h-0 overflow-auto space-y-2 p-3" extra={converted.pending && <Spinner className="size-3.5" />}>
        {converted.error ? (
          <p className="text-xs text-danger">{errorMessage(converted.error)}</p>
        ) : (
          converted.result && (
            <>
              <p className="flex items-center justify-between text-sm">
                <span className="text-fg-muted">{t('ui.octal')}</span>
                <span className="font-mono font-semibold text-fg">{converted.result.octal}</span>
              </p>
              <p className="flex items-center justify-between text-sm">
                <span className="text-fg-muted">{t('ui.symbolic')}</span>
                <span className="font-mono font-semibold text-fg">{converted.result.symbolic}</span>
              </p>
              <p className="flex items-center justify-between text-xs">
                <span className="text-fg-muted">{t('ui.full')}</span>
                <span className="font-mono text-fg">{converted.result.symbolicFull}</span>
              </p>
              <div className="mt-1">
                {triadText(t('ui.owner'), converted.result.owner)}
                {triadText(t('ui.group'), converted.result.group)}
                {triadText(t('ui.other'), converted.result.other)}
              </div>
              <div>
                <p className="text-xs font-medium text-fg-muted">{t('ui.special')}</p>
                <div className="mt-1 flex flex-wrap gap-1.5">
                  <Badge variant={converted.result.special.setuid ? 'warning' : 'neutral'}>{t('ui.setuid')}</Badge>
                  <Badge variant={converted.result.special.setgid ? 'warning' : 'neutral'}>{t('ui.setgid')}</Badge>
                  <Badge variant={converted.result.special.sticky ? 'warning' : 'neutral'}>{t('ui.sticky')}</Badge>
                </div>
              </div>
              <div>
                <p className="text-xs font-medium text-fg-muted">{t('ui.risks')}</p>
                {converted.result.risks.length === 0 ? (
                  <p className="mt-1 text-xs text-success">{t('ui.noRisks')}</p>
                ) : (
                  <div className="mt-1 space-y-0.5">
                    {converted.result.risks.map((risk) => (
                      <p key={risk} className="text-xs text-danger">{t(`risk.${risk}`)}</p>
                    ))}
                  </div>
                )}
              </div>
              <p className="text-xs text-fg-muted">
                {t('ui.suggestion')}: <span className="font-mono text-fg">{converted.result.suggestion}</span>
              </p>
            </>
          )
        )}
      </Panel>
    </div>
  )
}
