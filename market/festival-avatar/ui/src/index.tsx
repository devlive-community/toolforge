import { useEffect, useState } from 'react'
import { Button, Input, Panel, Spinner, toast } from '@toolforge/ui'
import { CopyButton, host, usePlugin } from '@toolforge/plugin-ui-sdk'
import { ImagePlus, PartyPopper } from 'lucide-react'

interface Template {
  id: string
  festival: string
  accent: string
}
interface ComposeOut {
  svg: string
  width: number
  height: number
  mime: string
  template: string
}

export default function FestivalAvatar() {
  const { call, t, errorMessage } = usePlugin()
  const [templates, setTemplates] = useState<Template[] | null>(null)
  const [template, setTemplate] = useState<string | null>(null)
  const [path, setPath] = useState('') // tf-allow: 默认值
  const [size, setSize] = useState(512) // tf-allow: 默认值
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
      setOut(await call<ComposeOut>('compose', { template, imagePath: path.trim(), size }))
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
      const target = await host.dialog.saveFile(`avatar-${out.template}.svg`, [{ name: 'SVG', extensions: ['svg'] }])
      if (!target) return
      await host.fs.writeText(target, out.svg)
      toast.success(t('ui.saved'))
    } catch (caught) {
      toast.error(errorMessage(caught))
    }
  }

  return (
    <div className="flex h-full min-h-0 flex-col gap-3">
      <Panel icon={<PartyPopper />} title={t('ui.template')} bodyClassName="space-y-2 p-3" extra={pending && <Spinner className="size-3.5" />}>
        <div className="flex flex-wrap gap-1.5">
          {templates?.map((item) => (
            <button
              key={item.id}
              type="button"
              onClick={() => setTemplate(item.id)}
              className={
                template === item.id
                  ? 'flex items-center gap-1.5 rounded-full px-3 py-1 text-xs font-medium text-white'
                  : 'flex items-center gap-1.5 rounded-full border border-border px-3 py-1 text-xs text-fg-muted hover:text-fg'
              }
              style={template === item.id ? { backgroundColor: item.accent } : undefined}
            >
              <span className="inline-block size-2 rounded-full" style={{ backgroundColor: item.accent }} />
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
        <div className="flex items-center gap-2">
          <label className="text-xs text-fg-muted" htmlFor="avatar-size">{t('ui.size')}</label>
          <input
            id="avatar-size"
            type="number"
            min={128}
            max={1024}
            step={64}
            value={size}
            onChange={(event) => setSize(Number(event.target.value))}
            className="w-24 rounded-control border border-border bg-surface px-2 py-1 text-xs text-fg outline-none focus-visible:ring-2 focus-visible:ring-ring"
          />
          <Button size="sm" onClick={compose} disabled={pending || !template || !path.trim()} className="ml-auto">
            {t('ui.compose')}
          </Button>
        </div>
        {error ? <p className="text-xs text-danger">{errorMessage(error)}</p> : null}
      </Panel>
      <Panel icon={<PartyPopper />} title={out ? `${out.template} · ${out.width}×${out.height}` : t('ui.compose')} className="min-h-0 flex-1" bodyClassName="flex min-h-0 flex-col items-center overflow-auto gap-2 p-3">
        {out ? (
          <>
            <div className="flex gap-2">
              <CopyButton text={out.svg} label={t('ui.copySvg')} />
              <Button size="sm" variant="secondary" onClick={() => void download()}>
                {t('ui.download')}
              </Button>
            </div>
            <div className="rounded-full border border-border" style={{ width: Math.min(out.width, 320), height: Math.min(out.height, 320) }} dangerouslySetInnerHTML={{ __html: out.svg }} />
          </>
        ) : (
          <p className="text-xs text-fg-subtle">{t('ui.empty')}</p>
        )}
      </Panel>
    </div>
  )
}
