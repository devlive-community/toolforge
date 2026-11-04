import { useState } from 'react'
import { Badge, Button, Input, Panel, SegmentedControl, Spinner } from '@toolforge/ui'
import { useDebouncedCall, usePlugin } from '@toolforge/plugin-ui-sdk'
import { Download, Server } from 'lucide-react'

interface GenerateOut {
  config: string
  notes: string[]
}

const SCENARIOS = ['proxy', 'static', 'load_balance'] as const
type Scenario = (typeof SCENARIOS)[number]

export default function NginxConfigGenerator() {
  const { t, errorMessage } = usePlugin()
  const [scenario, setScenario] = useState<Scenario>('proxy')
  const [listen, setListen] = useState(80) // tf-allow: 默认值
  const [names, setNames] = useState('example.com') // tf-allow: 默认值
  const [upstream, setUpstream] = useState('http://127.0.0.1:3000') // tf-allow: 默认值
  const [root, setRoot] = useState('/var/www') // tf-allow: 默认值
  const [https, setHttps] = useState(false)
  const [gzip, setGzip] = useState(true) // tf-allow: 默认值
  const [websocket, setWebsocket] = useState(false)
  const args = { scenario, listen, serverNames: names.trim(), upstream: upstream.trim() || undefined, root: root.trim() || undefined, https, gzip, websocket }
  const generate = useDebouncedCall<GenerateOut>(names.trim() ? 'generate' : null, args, [scenario, listen, names, upstream, root, https, gzip, websocket])

  const download = () => {
    if (!generate.result) return
    const blob = new Blob([generate.result.config], { type: 'text/plain' })
    const url = URL.createObjectURL(blob)
    const anchor = document.createElement('a')
    anchor.href = url
    anchor.download = 'nginx.conf'
    anchor.click()
    URL.revokeObjectURL(url)
  }

  return (
    <div className="flex h-full min-h-0 flex-col gap-3">
      <SegmentedControl
        value={scenario}
        onValueChange={(value) => setScenario(value as Scenario)}
        aria-label={t('ui.scenario')}
        options={SCENARIOS.map((key) => ({ value: key, label: t(`scenarios.${key}`) }))}
      />
      <div className="grid min-h-0 flex-1 grid-cols-2 gap-3">
        <Panel icon={<Server />} title={t('ui.params')} bodyClassName="space-y-2.5 p-3">
          <Input type="number" value={String(listen)} onChange={(event) => setListen(Number(event.target.value))} placeholder={t('api.generate.listen')} aria-label={t('api.generate.listen')} />
          <Input value={names} onChange={(event) => setNames(event.target.value)} placeholder={t('api.generate.serverNames')} aria-label={t('api.generate.serverNames')} />
          {scenario === 'proxy' && <Input value={upstream} onChange={(event) => setUpstream(event.target.value)} placeholder={t('api.generate.upstream')} aria-label={t('api.generate.upstream')} />}
          {scenario === 'static' && <Input value={root} onChange={(event) => setRoot(event.target.value)} placeholder={t('api.generate.root')} aria-label={t('api.generate.root')} />}
          <label className="flex items-center gap-1.5 text-xs text-fg-muted">
            <input type="checkbox" checked={https} onChange={(event) => setHttps(event.target.checked)} className="size-3.5" />
            {t('api.generate.https')}
          </label>
          {scenario === 'proxy' && (
            <label className="flex items-center gap-1.5 text-xs text-fg-muted">
              <input type="checkbox" checked={websocket} onChange={(event) => setWebsocket(event.target.checked)} className="size-3.5" />
              {t('api.generate.websocket')}
            </label>
          )}
          {scenario !== 'load_balance' && (
            <label className="flex items-center gap-1.5 text-xs text-fg-muted">
              <input type="checkbox" checked={gzip} onChange={(event) => setGzip(event.target.checked)} className="size-3.5" />
              {t('api.generate.gzip')}
            </label>
          )}
        </Panel>
        <Panel
          icon={<Server />}
          title={t('ui.config')}
          className="min-h-0"
          bodyClassName="min-h-0 overflow-auto space-y-2 p-3"
          extra={generate.pending && <Spinner className="size-3.5" />}
        >
          {generate.error ? (
            <p className="text-xs text-danger">{errorMessage(generate.error)}</p>
          ) : (
            generate.result && (
              <>
                {generate.result.notes.map((note) => (
                  <Badge key={note} variant="neutral">{t(`notes.${note}`)}</Badge>
                ))}
                <textarea readOnly value={generate.result.config} aria-label={t('ui.config')} className="h-64 w-full resize-none rounded-control border border-border bg-surface p-2 font-mono text-[11px] text-fg outline-none" />
                <Button size="sm" variant="secondary" onClick={download}>
                  <Download className="size-3.5" />
                  {t('ui.export')}
                </Button>
              </>
            )
          )}
        </Panel>
      </div>
    </div>
  )
}
