import { useState } from 'react'
import { Badge, Button, Panel, Spinner } from '@toolforge/ui'
import { CopyButton, usePlugin } from '@toolforge/plugin-ui-sdk'
import { Anchor, FileCode2, Wand2 } from 'lucide-react'

interface Template {
  id: string
  hook: string
  content: string
}
interface ExplainOut {
  source: string
  commands: string[]
  notes: string[]
  risks: string[]
  usesStagedFiles: boolean
}
interface GenerateOut {
  hook: string
  path: string
  content: string
}

const SAMPLE = '#!/bin/sh\n# Started by pre-commit\npre-commit run --all-files\nexit 1\n' // tf-allow: 示例输入

export default function GitHooksManager() {
  const { call, t, errorMessage } = usePlugin()
  const [templates, setTemplates] = useState<Template[] | null>(null)
  const [content, setContent] = useState(SAMPLE) // tf-allow: 默认值
  const [explain, setExplain] = useState<ExplainOut | null>(null)
  const [generated, setGenerated] = useState<GenerateOut | null>(null)
  const [maxMb, setMaxMb] = useState(10) // tf-allow: 默认值
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState<unknown>(null)

  const loadTemplates = async () => {
    if (templates || busy) return
    setBusy(true)
    setError(null)
    try {
      setTemplates(await call<Template[]>('templates'))
    } catch (caught) {
      setError(caught)
    } finally {
      setBusy(false)
    }
  }

  const diagnose = async () => {
    if (!content.trim() || busy) return
    setBusy(true)
    setError(null)
    try {
      setExplain(await call<ExplainOut>('explain', { content }))
    } catch (caught) {
      setError(caught)
    } finally {
      setBusy(false)
    }
  }

  const generate = async (id: string) => {
    setBusy(true)
    setError(null)
    try {
      setGenerated(await call<GenerateOut>('generate', { template: id, maxMb }))
    } catch (caught) {
      setError(caught)
    } finally {
      setBusy(false)
    }
  }

  return (
    <div className="flex h-full min-h-0 flex-col gap-3 overflow-auto">
      <Panel icon={<Wand2 />} title={t('ui.templates')} bodyClassName="space-y-2 p-3" extra={busy && <Spinner className="size-3.5" />}>
        {!templates && (
          <Button size="sm" onClick={loadTemplates} disabled={busy}>
            <Wand2 />
            {t('ui.templates')}
          </Button>
        )}
        {templates?.map((template) => (
          <div key={template.id} className="border-t border-border py-1.5 first:border-t-0 first:pt-0">
            <p className="flex items-center justify-between gap-2">
              <span className="flex items-center gap-1.5 text-xs font-medium text-fg">
                <Badge variant="primary">{template.hook}</Badge>
                {template.id}
              </span>
              <Button size="sm" variant="secondary" onClick={() => generate(template.id)}>
                {t('ui.install')}
              </Button>
            </p>
            <p className="mt-0.5 text-[11px] text-fg-muted">{t(`templates.${template.id}`)}</p>
          </div>
        ))}
        <div className="flex items-center gap-2">
          <label className="text-xs text-fg-muted" htmlFor="maxMb">{t('ui.maxMb')}</label>
          <input
            id="maxMb"
            type="number"
            min={1}
            value={maxMb}
            onChange={(event) => setMaxMb(Number(event.target.value))}
            className="w-20 rounded-control border border-border bg-surface px-2 py-1 text-xs text-fg outline-none focus-visible:ring-2 focus-visible:ring-ring"
          />
        </div>
        {generated && (
          <div className="rounded-control bg-surface-2 p-2">
            <p className="flex items-center justify-between text-xs">
              <span>
                <Badge variant="success">{generated.hook}</Badge>
                <span className="ml-2 font-mono text-[11px] text-fg-muted">{generated.path}</span>
              </span>
              <CopyButton text={generated.content} label={t('ui.copy')} />
            </p>
            <pre className="mt-1.5 max-h-40 overflow-auto font-mono text-[11px] text-fg">{generated.content}</pre>
          </div>
        )}
      </Panel>
      <Panel icon={<Anchor />} title={t('ui.paste')} bodyClassName="space-y-2 p-3">
        <textarea
          value={content}
          onChange={(event) => setContent(event.target.value)}
          spellCheck={false}
          aria-label={t('api.explain.content')}
          className="h-28 w-full resize-none rounded-control border border-border bg-surface p-2 font-mono text-[11px] text-fg outline-none focus-visible:ring-2 focus-visible:ring-ring"
        />
        <Button size="sm" onClick={diagnose} disabled={busy || !content.trim()}>
          <FileCode2 />
          {t('ui.diagnose')}
        </Button>
        {error ? (
          <p className="text-xs text-danger">{errorMessage(error)}</p>
        ) : (
          explain && (
            <div className="space-y-1.5 border-t border-border pt-2">
              <p className="flex items-center gap-2">
                <Badge variant="info">{t(`source.${explain.source}`)}</Badge>
                {explain.usesStagedFiles && <Badge>{t('ui.staged')}</Badge>}
              </p>
              {explain.commands.length > 0 && (
                <div>
                  <p className="text-xs font-medium text-fg-muted">{t('ui.commands')}</p>
                  <div className="mt-1 flex flex-wrap gap-1.5">
                    {explain.commands.map((command) => (
                      <Badge key={command} variant="primary">{command}</Badge>
                    ))}
                  </div>
                </div>
              )}
              {explain.notes.length > 0 && (
                <div>
                  <p className="text-xs font-medium text-fg-muted">{t('ui.notes')}</p>
                  {explain.notes.map((note) => (
                    <p key={note} className="text-xs text-fg-muted">{t(`notes.${note}`)}</p>
                  ))}
                </div>
              )}
              <div>
                <p className="text-xs font-medium text-fg-muted">{t('ui.risks')}</p>
                {explain.risks.length === 0 ? (
                  <p className="text-xs text-success">{t('ui.noRisks')}</p>
                ) : (
                  explain.risks.map((risk) => (
                    <p key={risk} className="text-xs text-danger">{t(`risk.${risk}`)}</p>
                  ))
                )}
              </div>
            </div>
          )
        )}
      </Panel>
    </div>
  )
}
