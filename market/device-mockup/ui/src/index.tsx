import { useEffect, useState } from 'react'
import { Button, Input, Panel, Spinner, toast } from '@toolforge/ui'
import { CopyButton, host, usePlugin } from '@toolforge/plugin-ui-sdk'
import { Smartphone, ImagePlus } from 'lucide-react'

interface Template {
  id: string
  screenWidth: number
  screenHeight: number
  kind: string
}
interface ComposeOut {
  svg: string
  width: number
  height: number
  mime: string
  template: string
}

export default function DeviceMockup() {
  const { call, t, errorMessage } = usePlugin()
  const [templates, setTemplates] = useState<Template[] | null>(null)
  const [template, setTemplate] = useState<string | null>(null)
  const [path, setPath] = useState('') // tf-allow: 默认值
  const [background, setBackground] = useState('') // tf-allow: 默认值
  const [scale, setScale] = useState(1) // tf-allow: 默认值
  const [out, setOut] = useState<ComposeOut | null>(null)
  const [pending, setPending] = useState(false)
  const [error, setError] = useState<unknown>(null)

  useEffect(() => {
    let mounted = true
    call<Template[]>('templates')
      .then((list) => {
        if (!mounted) return
        setTemplates(list)
        setTemplate(list[0]?.id ?? null)
      })
      .catch((caught) => setError(caught))
    return () => {
      mounted = false
    }
  }, [call])

  const pick = async () => {
    const picked = await host.dialog.openFile([{ name: 'PNG/JPEG', extensions: ['png', 'jpg', 'jpeg', 'gif', 'webp', 'bmp'] }])
    if (picked) setPath(picked)
  }

  const compose = async () => {
    if (!template || !path.trim() || pending) return
    setPending(true)
    setError(null)
    try {
      setOut(
        await call<ComposeOut>('compose', {
          template,
          imagePath: path.trim(),
          background: background.trim() || undefined,
          scale,
        }),
      )
    } catch (caught) {
      setError(caught)
    } finally {
      setPending(false)
    }
  }

  // WebView 不支持 <a download>：通过系统保存对话框选择路径后写入
  const download = async () => {
    if (!out) return
    try {
      const target = await host.dialog.saveFile(`mockup-${out.template}.svg`, [{ name: 'SVG', extensions: ['svg'] }])
      if (!target) return
      await host.fs.writeText(target, out.svg)
      toast.success(t('ui.saved'))
    } catch (caught) {
      toast.error(errorMessage(caught))
    }
  }

  const active = templates?.find((item) => item.id === template)

  return (
    <div className="flex h-full min-h-0 flex-col gap-3">
      <Panel icon={<Smartphone />} title={t('ui.template')} bodyClassName="space-y-2 p-3" extra={pending && <Spinner className="size-3.5" />}>
        <div className="flex flex-wrap gap-1.5">
          {templates?.map((item) => (
            <button
              key={item.id}
              type="button"
              onClick={() => setTemplate(item.id)}
              className={
                template === item.id
                  ? 'rounded-full bg-primary-soft px-3 py-1 text-xs font-medium text-primary-fg'
                  : 'rounded-full border border-border px-3 py-1 text-xs text-fg-muted hover:text-fg'
              }
            >
              {t(`templates.${item.id}`)}
            </button>
          ))}
        </div>
        <div className="flex gap-2">
          <Input value={path} onChange={(event) => setPath(event.target.value)} placeholder={t('ui.path')} aria-label={t('ui.path')} wrapperClassName="min-w-0 flex-1" />
          <Button size="sm" variant="secondary" onClick={pick}>
            <ImagePlus />
            {t('ui.pick')}
          </Button>
        </div>
        <div className="flex flex-wrap items-center gap-2">
          <label className="flex items-center gap-1.5 text-xs text-fg-muted">
            {t('ui.background')}
            <input
              value={background}
              onChange={(event) => setBackground(event.target.value)}
              placeholder={t('ui.transparent')}
              aria-label={t('ui.background')}
              className="w-24 rounded-control border border-border bg-surface px-2 py-1 font-mono text-xs text-fg outline-none focus-visible:ring-2 focus-visible:ring-ring"
            />
          </label>
          <label className="flex items-center gap-1.5 text-xs text-fg-muted">
            {t('ui.scale')}
            <input
              type="range"
              min={0.25}
              max={2}
              step={0.25}
              value={scale}
              onChange={(event) => setScale(Number(event.target.value))}
              className="accent-primary"
              aria-label={t('ui.scale')}
            />
            <span className='w-8 tabular-nums'>{scale}{'×'}</span>
          </label>
          <Button size="sm" onClick={compose} disabled={pending || !template || !path.trim()} className="ml-auto">
            {t('ui.compose')}
          </Button>
        </div>
        {active && (
          <p className="text-[11px] text-fg-subtle">
            {active.screenWidth}{'×'}{active.screenHeight}{' · '}{active.kind}
          </p>
        )}
        {error ? <p className="text-xs text-danger">{errorMessage(error)}</p> : null}
      </Panel>
      <Panel icon={<Smartphone />} title={out ? `${out.template} · ${out.width}×${out.height}` : t('ui.compose')} className="min-h-0 flex-1" bodyClassName="flex min-h-0 flex-col items-center overflow-auto gap-2 p-3">
        {out ? (
          <>
            <div className="flex gap-2">
              <CopyButton text={out.svg} label={t('ui.copySvg')} />
              <Button size="sm" variant="secondary" onClick={() => void download()}>
                {t('ui.download')}
              </Button>
            </div>
            <div
              className="rounded-control border border-border"
              style={{ width: Math.min(360, out.width * (360 / out.width)), maxHeight: 460 }}
              dangerouslySetInnerHTML={{ __html: out.svg }}
            />
          </>
        ) : (
          <p className="text-xs text-fg-subtle">{t('ui.empty')}</p>
        )}
      </Panel>
    </div>
  )
}
