import { useEffect, useState } from 'react'
import { Button, CodeEditor, Input, Panel, Progress, Select, Spinner, Switch, toast } from '@toolforge/ui'
import { CopyButton, ResourceItem, useLaunchInput, usePlugin, usePluginState, useResources } from '@toolforge/plugin-ui-sdk'
import { ArrowLeftRight, Brain, PenLine, Sparkles, Square, Wand2 } from 'lucide-react'
import { ACTIONS, LANGUAGES, useGeneration, type Action } from './useGeneration'

const MODELS = ['qwen2.5-1.5b-instruct', 'qwen2.5-0.5b-instruct'] as const

interface Settings {
  action: Action
  language: string
  instruction: string
  markdown: boolean
  model: string | null
}

const DEFAULTS: Settings = { action: 'polish', language: 'English', instruction: '', markdown: false, model: null }

export function AiWriter() {
  const { t, errorMessage } = usePlugin()
  const resources = useResources()
  const generation = useGeneration()
  const [settings, setSettings] = usePluginState<Settings>('settings', DEFAULTS)
  const [input, setInput] = useState('')
  const update = (patch: Partial<Settings>) => setSettings((prev) => ({ ...prev, ...patch }))

  useLaunchInput((text) => setInput(text))

  const installed = MODELS.filter((id) => resources.get(id)?.installed)
  // 选中的模型被删除后回到「自动」：用已下载的最好的模型
  const model = settings.model && installed.includes(settings.model as (typeof MODELS)[number]) ? settings.model : null
  const ready = installed.length > 0

  useEffect(() => {
    if (generation.status === 'failed' && generation.error && generation.error.code !== 'task.cancelled') toast.error(errorMessage(generation.error))
  }, [generation.status, generation.error, errorMessage])

  const run = () => {
    if (!input.trim() || generation.running) return
    void generation.start({
      action: settings.action,
      text: input,
      language: settings.language,
      instruction: settings.instruction,
      markdown: settings.markdown,
      model: model ?? undefined,
    })
  }

  const output = generation.result?.text ?? generation.partial
  const progress = generation.progress && generation.progress.total > 0 ? (generation.progress.done / generation.progress.total) * 100 : null
  const canRun = ready && input.trim().length > 0 && !generation.running && (settings.action !== 'custom' || settings.instruction.trim().length > 0)

  return (
    <div className="grid h-full min-h-0 grid-cols-[minmax(260px,300px)_minmax(0,1fr)] gap-3">
      <div className="flex min-h-0 flex-col gap-3 overflow-auto">
        <Panel icon={<Brain />} title={t('model.title')} className="shrink-0" bodyClassName="space-y-2 p-3">
          {MODELS.map((id) => (
            <ResourceItem
              key={id}
              resources={resources}
              id={id}
              selected={installed.includes(id) && (model ?? installed[0]) === id}
              onSelect={installed.includes(id) ? () => update({ model: id }) : undefined}
            />
          ))}
          <p className="text-[11px] text-fg-subtle">{t('model.hint')}</p>
        </Panel>
        <Panel icon={<Wand2 />} title={t('action.title')} className="shrink-0" bodyClassName="space-y-3 p-3">
          <div className="grid grid-cols-2 gap-1.5">
            {ACTIONS.map((action) => (
              <Button key={action} size="sm" variant={settings.action === action ? 'primary' : 'outline'} onClick={() => update({ action })}>
                {t(`actions.${action}`)}
              </Button>
            ))}
          </div>
          <p className="text-xs text-fg-muted">{t(`actionHints.${settings.action}`)}</p>
          {settings.action === 'translate' && (
            <Select
              value={settings.language}
              onValueChange={(language) => update({ language })}
              options={LANGUAGES.map((value) => ({ value, label: t(`languages.${value}`) }))}
            />
          )}
          {settings.action === 'custom' && (
            <Input value={settings.instruction} onChange={(e) => update({ instruction: e.target.value })} placeholder={t('action.instruction')} aria-label={t('action.instruction')} maxLength={500} />
          )}
          <label className="flex items-center justify-between gap-2 text-[13px] text-fg">
            {t('action.markdown')}
            <Switch checked={settings.markdown} onCheckedChange={(markdown) => update({ markdown })} aria-label={t('action.markdown')} />
          </label>
        </Panel>
      </div>
      <div className="grid min-h-0 grid-rows-2 gap-3">
        <Panel
          icon={<PenLine />}
          title={t('input.title')}
          extra={<span className="text-xs text-fg-subtle">{t('input.count', { count: input.length })}</span>}
          actions={
            generation.running ? (
              <Button size="sm" onClick={generation.cancel}>
                <Square />
                {t('run.stop')}
              </Button>
            ) : (
              <Button size="sm" variant="primary" disabled={!canRun} onClick={run}>
                <Sparkles />
                {t('run.start')}
              </Button>
            )
          }
          footer={!ready ? <span className="text-warning">{t('model.needed')}</span> : <span>{t('input.footer')}</span>}
        >
          <CodeEditor value={input} onChange={setInput} language="text" placeholder={t('input.placeholder')} aria-label={t('input.title')} />
        </Panel>
        <Panel
          icon={<Sparkles />}
          title={t('output.title')}
          extra={
            generation.running ? (
              <span className="flex items-center gap-1.5 text-xs text-fg-subtle">
                <Spinner className="size-3" />
                {t(`stages.${generation.stage ?? 'ai.load'}`)}
              </span>
            ) : generation.result ? (
              <span className="text-xs text-fg-subtle">
                {t('output.stats', { tokens: generation.result.tokens, seconds: (generation.result.elapsedMs / 1000).toFixed(1) })}
                {generation.result.truncated && ` · ${t('output.truncated')}`}
              </span>
            ) : null
          }
          actions={
            generation.result && (
              <>
                <Button size="sm" onClick={() => setInput(generation.result?.text ?? '')}>
                  <ArrowLeftRight />
                  {t('output.useAsInput')}
                </Button>
                <CopyButton text={generation.result.text} />
              </>
            )
          }
          footer={generation.running && <Progress value={generation.stage === 'ai.load' ? null : progress} />}
        >
          <CodeEditor value={output} readOnly language="text" placeholder={t('output.placeholder')} aria-label={t('output.title')} />
        </Panel>
      </div>
    </div>
  )
}
