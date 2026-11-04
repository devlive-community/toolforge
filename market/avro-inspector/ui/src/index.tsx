import { useState } from 'react'
import { Badge, Button, Panel, Spinner } from '@toolforge/ui'
import { usePlugin } from '@toolforge/plugin-ui-sdk'
import { FileSearch } from 'lucide-react'

interface AvscField {
  name: string
  schema: unknown
}
interface AvscOut {
  kind: string
  name?: string | null
  schemaType: unknown
  fields: AvscField[]
  validJson: boolean
}
interface OcfOut {
  kind: string
  version: number
  codec: string
  metadata: [string, string][]
  blockCount: number
  syncBytesHex: string
  schemaSummary?: AvscOut | null
}
interface InspectOut {
  format: string
  avsc?: AvscOut | null
  ocf?: OcfOut | null
}

export default function AvroInspector() {
  const { call, t, errorMessage } = usePlugin()
  const [path, setPath] = useState('') // tf-allow: 默认值
  const [pending, setPending] = useState(false)
  const [out, setOut] = useState<InspectOut | null>(null)
  const [error, setError] = useState<unknown>(null)

  const inspect = async () => {
    if (!path.trim() || pending) return
    setPending(true)
    setError(null)
    try {
      setOut(await call<InspectOut>('inspect', { path: path.trim() }))
    } catch (caught) {
      setError(caught)
    } finally {
      setPending(false)
    }
  }

  const avsc = out?.avsc ?? out?.ocf?.schemaSummary ?? null

  return (
    <div className="flex h-full min-h-0 flex-col gap-3">
      <Panel icon={<FileSearch />} title={t('ui.path')} bodyClassName="space-y-2 p-3">
        <div className="flex gap-2">
          <input
            value={path}
            onChange={(event) => setPath(event.target.value)}
            onKeyDown={(event) => event.key === 'Enter' && inspect()}
            placeholder="data.avro / schema.avsc"
            aria-label={t('api.inspect.path')}
            className="min-w-0 flex-1 rounded-control border border-border bg-surface px-2 py-1.5 font-mono text-xs text-fg outline-none focus-visible:ring-2 focus-visible:ring-ring"
          />
          <Button size="sm" onClick={inspect} disabled={pending || !path.trim()}>
            {pending ? <Spinner className="size-3.5" /> : <FileSearch className="size-3.5" />}
            {t('ui.inspect')}
          </Button>
        </div>
      </Panel>
      <Panel icon={<FileSearch />} title={out ? t(`ui.${out.format === 'avsc' ? 'avsc' : 'ocf'}`) : t('ui.format')} className="min-h-0 flex-1" bodyClassName="min-h-0 overflow-auto space-y-2 p-3">
        {error ? (
          <p className="text-xs text-danger">{errorMessage(error)}</p>
        ) : (
          out && (
            <>
              <div className="flex flex-wrap gap-1.5">
                <Badge variant="primary">{out.format}</Badge>
                {out.ocf && (
                  <>
                    <Badge>{t('ui.version')}: {out.ocf.version}</Badge>
                    <Badge variant={out.ocf.codec === 'null' ? 'neutral' : 'info'}>{t('ui.codec')}: {out.ocf.codec}</Badge>
                    <Badge variant="success">{t('ui.blocks', { count: out.ocf.blockCount })}</Badge>
                  </>
                )}
                {avsc && avsc.validJson && <Badge variant="success">{t('ui.validJson')}</Badge>}
              </div>
              {out.ocf && (
                <>
                  <div>
                    <p className="text-xs font-medium text-fg-muted">{t('ui.metadata')}</p>
                    {out.ocf.metadata.map(([key, value]) => (
                      <p key={key} className="flex justify-between gap-3 text-xs">
                        <span className="shrink-0 font-mono text-fg">{key}</span>
                        <span className="min-w-0 truncate font-mono text-fg-muted">{value}</span>
                      </p>
                    ))}
                  </div>
                  <p className="truncate text-[11px] text-fg-subtle">{t('ui.sync')}: {out.ocf.syncBytesHex}</p>
                </>
              )}
              {avsc && (
                <div>
                  <p className="text-xs font-medium text-fg-muted">
                    {avsc.name ?? '—'} · {t('ui.schemaType')}: {typeof avsc.schemaType === 'string' ? avsc.schemaType : JSON.stringify(avsc.schemaType)}
                  </p>
                  <div className="mt-1 space-y-0.5">
                    {avsc.fields.map((field) => (
                      <p key={field.name} className="flex justify-between gap-3 border-t border-border py-1 text-xs">
                        <span className="font-mono text-fg">{field.name}</span>
                        <span className="min-w-0 truncate font-mono text-fg-muted">{JSON.stringify(field.schema)}</span>
                      </p>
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
