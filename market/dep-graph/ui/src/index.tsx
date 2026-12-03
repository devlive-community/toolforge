import { useState } from 'react'
import { Badge, Panel, Spinner } from '@toolforge/ui'
import { useDebouncedCall, usePlugin } from '@toolforge/plugin-ui-sdk'
import { Network, FileCode2, Package } from 'lucide-react'

interface DepNode {
  id: string
  version: string
  scope?: string | null
}
interface Edge {
  from: string
  to: string
}
interface GraphOut {
  root: string
  kind: string
  nodes: DepNode[]
  edges: Edge[]
  cycles: string[]
  topFanIn: string[]
  mermaid: string
}

const SAMPLE_CARGO = '[package]\nname = "demo"\nversion = "0.1.0"\n\n[dependencies]\nserde = "1"\nserde_json = "1"\ntokio = { version = "1", features = ["full"] }\nanyhow = "1"\n\n[dev-dependencies]\ncriterion = "0.5"' // tf-allow: 示例输入

export default function DepGraph() {
  const { t, errorMessage } = usePlugin()
  const [text, setText] = useState(SAMPLE_CARGO) // tf-allow: 默认值
  const [kind, setKind] = useState<'cargo' | 'npm'>('cargo')
  const graph = useDebouncedCall<GraphOut>(text.trim() ? 'parse' : null, { manifestText: text, kind }, [text, kind])

  return (
    <div className="flex h-full min-h-0 flex-col gap-3">
      <Panel icon={<FileCode2 />} title={t('ui.input')} bodyClassName="space-y-2 p-3">
        <div className="flex gap-1.5">
          {(['cargo', 'npm'] as const).map((option) => (
            <button
              key={option}
              type="button"
              onClick={() => setKind(option)}
              className={
                kind === option
                  ? 'rounded-full bg-primary-soft px-3 py-1 text-xs font-medium text-primary-fg'
                  : 'rounded-full border border-border px-3 py-1 text-xs text-fg-muted hover:text-fg'
              }
            >
              {option === 'cargo' ? 'Cargo.toml' : 'package.json'}
            </button>
          ))}
        </div>
        <textarea
          value={text}
          onChange={(event) => setText(event.target.value)}
          spellCheck={false}
          aria-label={t('api.parse.manifestText')}
          className="h-32 w-full resize-none rounded-control border border-border bg-surface p-2 font-mono text-[11px] text-fg outline-none focus-visible:ring-2 focus-visible:ring-ring"
        />
      </Panel>
      <Panel
        icon={<Network />}
        title={graph.result ? `${graph.result.root} · ${t('ui.nodes', { count: graph.result.nodes.length })} · ${t('ui.edges', { count: graph.result.edges.length })}` : t('ui.input')}
        className="min-h-0 flex-1"
        bodyClassName="min-h-0 overflow-auto space-y-3 p-3"
        extra={graph.pending && <Spinner className="size-3.5" />}
      >
        {graph.error ? (
          <p className="text-xs text-danger">{errorMessage(graph.error)}</p>
        ) : (
          graph.result && (
            <>
              <div>
                <p className="text-xs font-medium text-fg-muted">{t('ui.topFanIn')}</p>
                <div className="mt-1 flex flex-wrap gap-1.5">
                  {graph.result.topFanIn.map((id) => (
                    <Badge key={id} variant="info">{id}</Badge>
                  ))}
                </div>
              </div>
              <div>
                <p className="text-xs font-medium text-fg-muted">{t('ui.cycles')}</p>
                {graph.result.cycles.length === 0 ? (
                  <p className="mt-1 text-xs text-success">{t('ui.noCycles')}</p>
                ) : (
                  graph.result.cycles.map((cycle, index) => (
                    <p key={index} className="mt-1 truncate font-mono text-xs text-danger">{cycle}</p>
                  ))
                )}
              </div>
              <div>
                <div className="flex items-center justify-between">
                  <p className="text-xs font-medium text-fg-muted">{t('ui.mermaid')}</p>
                </div>
                <pre className="mt-1 max-h-48 overflow-auto rounded-control bg-surface-2 p-2 font-mono text-[11px] text-fg">{graph.result.mermaid}</pre>
              </div>
              <div>
                <p className="text-xs font-medium text-fg-muted"><Package className="mr-1 inline size-3" />{graph.result.nodes.length}</p>
                <div className="mt-1 flex flex-wrap gap-1.5">
                  {graph.result.nodes.map((node) => (
                    <Badge key={node.id} variant={node.scope ? 'warning' : 'neutral'}>
                      {node.id} {node.version}
                    </Badge>
                  ))}
                </div>
              </div>
            </>
          )
        )}
      </Panel>
    </div>
  )
}
