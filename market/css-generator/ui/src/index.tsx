import { useState } from 'react'
import { Input, Panel, Spinner } from '@toolforge/ui'
import { CopyButton, useDebouncedCall, usePlugin } from '@toolforge/plugin-ui-sdk'
import { Palette } from 'lucide-react'

interface RenderOut {
  kind: string
  css: string
  declarations: string[]
  preview: string
}

type Kind = 'gradient' | 'shadow' | 'radius' | 'flex'

const DEFAULTS: Record<Kind, string> = {
  gradient: 'type:linear;angle:135;stop1:#7c8cf8 0%;stop2:#8fd0a8 100%',
  shadow: 'layer1:0 4 6 0 #00000033;layer2:0 12 24 4 #00000022',
  radius: 'tl:16;tr:16;br:16;bl:16;smooth:60',
  flex: 'direction:row;justify:center;align:center;gap:8;wrap:nowrap',
}

export default function CssGenerator() {
  const { t, errorMessage } = usePlugin()
  const [kind, setKind] = useState<Kind>('gradient')
  const [params, setParams] = useState(DEFAULTS.gradient) // tf-allow: 默认值
  const rendered = useDebouncedCall<RenderOut>('render', { kind, params }, [kind, params])

  const switchKind = (next: Kind) => {
    setKind(next)
    setParams(DEFAULTS[next])
  }

  const fields: Record<Kind, { key: string; label: string }[]> = {
    gradient: [
      { key: 'type', label: t('ui.type') },
      { key: 'angle', label: t('ui.angle') },
      { key: 'stop1', label: t('ui.stop1') },
      { key: 'stop2', label: t('ui.stop2') },
      { key: 'stop3', label: t('ui.stop3') },
    ],
    shadow: [
      { key: 'layer1', label: t('ui.layer1') },
      { key: 'layer2', label: t('ui.layer2') },
    ],
    radius: [
      { key: 'tl', label: t('ui.tl') },
      { key: 'tr', label: t('ui.tr') },
      { key: 'br', label: t('ui.br') },
      { key: 'bl', label: t('ui.bl') },
      { key: 'smooth', label: t('ui.smooth') },
    ],
    flex: [
      { key: 'direction', label: t('ui.direction') },
      { key: 'justify', label: t('ui.justify') },
      { key: 'align', label: t('ui.align') },
      { key: 'wrap', label: t('ui.wrap') },
      { key: 'gap', label: t('ui.gap') },
    ],
  }

  const getParam = (key: string) => {
    const match = params
      .split(';')
      .find((pair) => pair.trim().toLowerCase().startsWith(`${key}:`))
    return match ? match.split(':').slice(1).join(':').trim() : ''
  }

  const setParam = (key: string, value: string) => {
    const pairs = params.split(';').filter((pair) => pair.trim())
    const index = pairs.findIndex((pair) => pair.trim().toLowerCase().startsWith(`${key}:`))
    const updated = value.trim() ? `${key}:${value.trim()}` : null
    if (index >= 0) {
      if (updated) pairs[index] = updated
      else pairs.splice(index, 1)
    } else if (updated) {
      pairs.push(updated)
    }
    setParams(pairs.join(';'))
  }

  return (
    <div className="flex h-full min-h-0 flex-col gap-3">
      <Panel icon={<Palette />} title={t('api.render.summary')} bodyClassName="space-y-2 p-3" extra={rendered.pending && <Spinner className="size-3.5" />}>
        <div className="flex gap-1.5">
          {(['gradient', 'shadow', 'radius', 'flex'] as const).map((option) => (
            <button
              key={option}
              type="button"
              onClick={() => switchKind(option)}
              className={
                kind === option
                  ? 'rounded-full bg-primary-soft px-3 py-1 text-xs font-medium text-primary-fg'
                  : 'rounded-full border border-border px-3 py-1 text-xs text-fg-muted hover:text-fg'
              }
            >
              {t(`ui.${option}`)}
            </button>
          ))}
        </div>
        <div className="grid grid-cols-2 gap-2">
          {fields[kind].map((field) => (
            <label key={field.key} className="flex items-center gap-2 text-xs text-fg-muted">
              <span className="w-16 shrink-0 text-right">{field.label}</span>
              <Input
                value={getParam(field.key)}
                onChange={(event) => setParam(field.key, event.target.value)}
                aria-label={field.label}
                wrapperClassName="min-w-0 flex-1"
              />
            </label>
          ))}
        </div>
        {rendered.error ? <p className="text-xs text-danger">{errorMessage(rendered.error)}</p> : null}
      </Panel>
      <Panel icon={<Palette />} title={t('ui.preview')} className="min-h-0 flex-1" bodyClassName="min-h-0 overflow-auto space-y-2 p-3">
        {rendered.result ? (
          <>
            <div className="rounded-control border border-border" dangerouslySetInnerHTML={{ __html: rendered.result.preview }} />
            <div className="flex items-center justify-between">
              <pre className="min-w-0 flex-1 overflow-auto rounded-control bg-surface-2 p-2 font-mono text-[11px] text-fg">{rendered.result.css}</pre>
              <div className="ml-2 shrink-0">
                <CopyButton text={rendered.result.css} label={t('ui.copy')} />
              </div>
            </div>
          </>
        ) : (
          <p className="text-xs text-fg-subtle">{t('ui.empty')}</p>
        )}
      </Panel>
    </div>
  )
}
