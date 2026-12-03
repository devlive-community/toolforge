import { useState } from 'react'
import { Badge, Input, Panel, Spinner } from '@toolforge/ui'
import { useDebouncedCall, usePlugin } from '@toolforge/plugin-ui-sdk'
import { Crosshair } from 'lucide-react'

interface SimpleSelector {
  text: string
  kind: string
  weight: number[]
  argument?: string | null
}
interface Compound {
  combinator: string
  simples: SimpleSelector[]
  weight: number[]
}
interface Warning {
  key: string
  detail: string
}
interface AnalyzeOut {
  selector: string
  compounds: Compound[]
  specificity: number[]
  warnings: Warning[]
  equals: string
}

const SAMPLE = '#app .list > li.active' // tf-allow: 示例输入

export default function CssSelectorInspector() {
  const { t, errorMessage } = usePlugin()
  const [selector, setSelector] = useState(SAMPLE) // tf-allow: 默认值
  const analyzed = useDebouncedCall<AnalyzeOut>(
    selector.trim() ? 'analyze' : null,
    { selector },
    [selector],
  )

  return (
    <div className="flex h-full min-h-0 flex-col gap-3">
      <Panel icon={<Crosshair />} title={t('ui.input')} bodyClassName="space-y-2 p-3">
        <Input value={selector} onChange={(event) => setSelector(event.target.value)} aria-label={t('api.analyze.selector')} className="font-mono" />
      </Panel>
      <Panel
        icon={<Crosshair />}
        title={analyzed.result ? `${t('ui.specificity')} (${analyzed.result.specificity.join(',')})` : t('ui.analyze')}
        className="min-h-0 flex-1"
        bodyClassName="min-h-0 overflow-auto space-y-2 p-3"
        extra={analyzed.pending && <Spinner className="size-3.5" />}
      >
        {analyzed.error ? (
          <p className="text-xs text-danger">{errorMessage(analyzed.error)}</p>
        ) : (
          analyzed.result && (
            <>
              <div className="flex gap-2">
                {analyzed.result.specificity.map((value, index) => (
                  <Badge key={index} variant={index === 0 && value > 0 ? 'primary' : 'neutral'} className="font-mono">
                    {['a', 'b', 'c'][index]}={value}
                  </Badge>
                ))}
                {analyzed.result.equals !== 'other' && analyzed.result.equals !== 'zero' && (
                  <Badge variant="info">{t(`equals.${analyzed.result.equals}`)}</Badge>
                )}
              </div>
              <div>
                <p className="text-xs font-medium text-fg-muted">{t('ui.compounds')}</p>
                {analyzed.result.compounds.map((compound, index) => (
                  <div key={index} className="border-t border-border py-1.5 first:border-t-0 first:pt-0">
                    {index > 0 && <Badge variant="info" className="mr-1.5">{t(`combinator.${compound.combinator}`)}</Badge>}
                    <div className="mt-1 flex flex-wrap gap-1.5">
                      {compound.simples.map((simple, simpleIndex) => (
                        <Badge
                          key={simpleIndex}
                          variant={simple.kind === 'id' ? 'primary' : simple.kind === 'class' ? 'success' : 'neutral'}
                          className="font-mono"
                          title={t(`simple.${simple.kind}`)}
                        >
                          {simple.text}
                        </Badge>
                      ))}
                    </div>
                    {compound.simples.some((simple) => simple.argument) && (
                      <p className="mt-0.5 text-[11px] text-fg-subtle">
                        {compound.simples
                          .filter((simple) => simple.argument)
                          .map((simple) => `(${simple.argument})`)
                          .join(' ')}
                      </p>
                    )}
                  </div>
                ))}
              </div>
              <div>
                <p className="text-xs font-medium text-fg-muted">{t('ui.warnings')}</p>
                {analyzed.result.warnings.length === 0 ? (
                  <p className="text-xs text-success">{t('ui.noWarnings')}</p>
                ) : (
                  analyzed.result.warnings.map((warning, index) => (
                    <p key={index} className="text-xs text-warning">
                      {t(`warning.${warning.key}`, { count: warning.detail })}
                      {warning.key === 'deep_nesting' ? '' : `: ${warning.detail}`}
                    </p>
                  ))
                )}
              </div>
            </>
          )
        )}
      </Panel>
    </div>
  )
}
