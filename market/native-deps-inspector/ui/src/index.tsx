import { useState } from 'react'
import { Badge, Button, Panel, Spinner } from '@toolforge/ui'
import { usePlugin } from '@toolforge/plugin-ui-sdk'
import { Binary } from 'lucide-react'

interface Dependency {
  name: string
  kind: string
}
interface InspectOut {
  format: string
  arch: string
  bits: number
  endianness: string
  dependencies: Dependency[]
  searchPaths: string[]
  notes: string[]
}

export default function NativeDepsInspector() {
  const { call, t, errorMessage } = usePlugin()
  const [path, setPath] = useState('') // tf-allow: 默认值
  const [out, setOut] = useState<InspectOut | null>(null)
  const [pending, setPending] = useState(false)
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

  return (
    <div className="flex h-full min-h-0 flex-col gap-3">
      <Panel icon={<Binary />} title={t('ui.path')} bodyClassName="space-y-2 p-3">
        <div className="flex gap-2">
          <input
            value={path}
            onChange={(event) => setPath(event.target.value)}
            onKeyDown={(event) => event.key === 'Enter' && inspect()}
            placeholder="/path/to/app"
            aria-label={t('api.inspect.path')}
            className="min-w-0 flex-1 rounded-control border border-border bg-surface px-2 py-1.5 font-mono text-xs text-fg outline-none focus-visible:ring-2 focus-visible:ring-ring"
          />
          <Button size="sm" onClick={inspect} disabled={pending || !path.trim()}>
            {pending ? <Spinner className="size-3.5" /> : <Binary className="size-3.5" />}
            {t('ui.inspect')}
          </Button>
        </div>
      </Panel>
      <Panel icon={<Binary />} title={out ? `${out.format} · ${t(`arch.${out.arch}`)}` : t('ui.inspect')} className="min-h-0 flex-1" bodyClassName="min-h-0 overflow-auto space-y-2 p-3">
        {error ? (
          <p className="text-xs text-danger">{errorMessage(error)}</p>
        ) : (
          out && (
            <>
              <div className="flex flex-wrap gap-1.5">
                <Badge variant="primary">{out.format.toUpperCase()}</Badge>
                <Badge>{t(`arch.${out.arch}`)}</Badge>
                {out.bits > 0 && <Badge>{out.bits}{'-bit'}</Badge>}
                <Badge variant="neutral">{out.endianness}</Badge>
              </div>
              <div>
                <p className="text-xs font-medium text-fg-muted">{t('ui.dependencies', { count: out.dependencies.length })}</p>
                {out.dependencies.map((dep) => (
                  <p key={dep.name} className="flex justify-between gap-3 border-t border-border py-1 text-xs">
                    <span className="min-w-0 truncate font-mono text-fg" title={dep.name}>{dep.name}</span>
                    <Badge variant={dep.kind === 'needed' ? 'neutral' : 'info'}>{t(`kind.${dep.kind}`)}</Badge>
                  </p>
                ))}
              </div>
              {out.searchPaths.length > 0 && (
                <div>
                  <p className="text-xs font-medium text-fg-muted">{t('ui.searchPaths')}</p>
                  {out.searchPaths.map((searchPath) => (
                    <p key={searchPath} className="truncate font-mono text-[11px] text-fg-muted">{searchPath}</p>
                  ))}
                </div>
              )}
              {out.notes.length > 0 && (
                <div>
                  <p className="text-xs font-medium text-fg-muted">{t('ui.notes')}</p>
                  {out.notes.map((note) => (
                    <p key={note} className="text-xs text-warning">{t(`note.${note}`)}</p>
                  ))}
                </div>
              )}
            </>
          )
        )}
      </Panel>
    </div>
  )
}
