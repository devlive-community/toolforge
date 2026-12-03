import { useState } from 'react'
import { Button, Input, Panel, Spinner, Switch, toast } from '@toolforge/ui'
import { usePlugin } from '@toolforge/plugin-ui-sdk'
import { MessageSquare, Play, Download } from 'lucide-react'

interface RenderOut {
  svg: string
  width: number
  height: number
  rendered: number
}

const SAMPLE = `l|text|你好，这个功能什么时候上线？
c|time|12:30
r|text|下周内发布，到时候通知大家
l|text|好的，期待！
l|image|截图占位
r|text|收到` // tf-allow: 示例输入

export default function ChatMockup() {
  const { call, t, errorMessage } = usePlugin()
  const [mode, setMode] = useState<'chat' | 'danmaku'>('chat')
  const [style, setStyle] = useState<'light' | 'dark'>('light')
  const [title, setTitle] = useState('产品讨论群') // tf-allow: 默认值
  const [messages, setMessages] = useState(SAMPLE) // tf-allow: 默认值
  const [watermark, setWatermark] = useState(true)
  const [out, setOut] = useState<RenderOut | null>(null)
  const [pending, setPending] = useState(false)
  const [error, setError] = useState<unknown>(null)

  const render = async () => {
    const list = messages
      .split('\n')
      .map((line) => line.trim())
      .filter(Boolean)
    if (!list.length || pending) return
    setPending(true)
    setError(null)
    try {
      setOut(await call<RenderOut>('render', { mode, style, title: title.trim() || undefined, messages: list, watermark }))
    } catch (caught) {
      setError(caught)
    } finally {
      setPending(false)
    }
  }

  const download = () => {
    if (!out) return
    const blob = new Blob([out.svg], { type: 'image/svg+xml' })
    const url = URL.createObjectURL(blob)
    const anchor = document.createElement('a')
    anchor.href = url
    anchor.download = `mockup-${mode}.svg`
    anchor.click()
    URL.revokeObjectURL(url)
    toast.success(t('ui.saved'))
  }

  return (
    <div className="flex h-full min-h-0 flex-col gap-3">
      <Panel icon={<MessageSquare />} title={t('api.render.summary')} bodyClassName="space-y-2 p-3" extra={pending && <Spinner className="size-3.5" />}>
        <div className="flex flex-wrap items-center gap-2">
          {(['chat', 'danmaku'] as const).map((option) => (
            <button
              key={option}
              type="button"
              onClick={() => setMode(option)}
              className={
                mode === option
                  ? 'rounded-full bg-primary-soft px-3 py-1 text-xs font-medium text-primary-fg'
                  : 'rounded-full border border-border px-3 py-1 text-xs text-fg-muted hover:text-fg'
              }
            >
              {t(`ui.${option}`)}
            </button>
          ))}
          {(['light', 'dark'] as const).map((option) => (
            <button
              key={option}
              type="button"
              onClick={() => setStyle(option)}
              className={
                style === option
                  ? 'rounded-full bg-primary-soft px-3 py-1 text-xs font-medium text-primary-fg'
                  : 'rounded-full border border-border px-3 py-1 text-xs text-fg-muted hover:text-fg'
              }
            >
              {t(`ui.${option}`)}
            </button>
          ))}
        </div>
        {mode === 'chat' && <Input value={title} onChange={(event) => setTitle(event.target.value)} aria-label={t('ui.title')} />}
        <textarea
          value={messages}
          onChange={(event) => setMessages(event.target.value)}
          spellCheck={false}
          aria-label={t('ui.messages')}
          placeholder={t('ui.hint')}
          className="h-32 w-full resize-none rounded-control border border-border bg-surface p-2 text-xs text-fg outline-none focus-visible:ring-2 focus-visible:ring-ring"
        />
        <div className="flex items-center gap-2">
          <label className="flex items-center gap-1.5 text-xs text-fg-muted">
            <Switch checked={watermark} onCheckedChange={setWatermark} aria-label={t('ui.watermark')} />
            {t('ui.watermark')}
          </label>
          <Button size="sm" onClick={render} disabled={pending || !messages.trim()} className="ml-auto">
            <Play />
            {t('ui.render')}
          </Button>
        </div>
        <p className="text-[11px] text-fg-subtle">{t('ui.hint')}</p>
        {error ? <p className="text-xs text-danger">{errorMessage(error)}</p> : null}
      </Panel>
      <Panel icon={<MessageSquare />} title={out ? `${out.width}×${out.height} · ${out.rendered}` : t('ui.render')} className="min-h-0 flex-1" bodyClassName="min-h-0 overflow-auto p-3">
        {out ? (
          <>
            <div className="flex gap-2 pb-2">
              <Button size="sm" variant="secondary" onClick={() => navigator.clipboard.writeText(out.svg).then(() => toast.success(t('common.copied')))}>
                {t('ui.copySvg')}
              </Button>
              <Button size="sm" variant="secondary" onClick={download}>
                <Download />
                {t('ui.download')}
              </Button>
            </div>
            <div className="mx-auto max-w-full rounded-control border border-border" style={{ width: Math.min(out.width, 460) }} dangerouslySetInnerHTML={{ __html: out.svg }} />
          </>
        ) : (
          <p className="text-xs text-fg-subtle">{t('ui.empty')}</p>
        )}
      </Panel>
    </div>
  )
}
