import { useEffect, useState } from 'react'
import { Button, Input, Panel, Spinner, toast } from '@toolforge/ui'
import { host, usePlugin } from '@toolforge/plugin-ui-sdk'
import { IdCard, ImagePlus, Download } from 'lucide-react'

interface Spec {
  id: string
  widthMm: number
  heightMm: number
  widthPx: number
  heightPx: number
}
interface ComposeOut {
  spec: string
  width: number
  height: number
  png: string
  layoutPng?: string | null
  layoutWidth?: number | null
  layoutHeight?: number | null
  replacedPercent: number
}

export default function IdPhotoMaker() {
  const { call, t, errorMessage } = usePlugin()
  const [specs, setSpecs] = useState<Spec[] | null>(null)
  const [spec, setSpec] = useState<string | null>(null)
  const [path, setPath] = useState('') // tf-allow: 默认值
  const [background, setBackground] = useState('#ffffff') // tf-allow: 默认值
  const [threshold, setThreshold] = useState(60) // tf-allow: 默认值
  const [layout, setLayout] = useState(false)
  const [out, setOut] = useState<ComposeOut | null>(null)
  const [pending, setPending] = useState(false)

  // WebView 不支持 <a download>：选择保存路径后由后端把 PNG 写成文件
  const download = async (dataUri: string, name: string) => {
    try {
      const path = await host.dialog.saveFile(name, [{ name: 'PNG', extensions: ['png'] }])
      if (!path) return
      await call('save', { dataUri, path })
      toast.success(t('ui.saved'))
    } catch (caught) {
      toast.error(errorMessage(caught))
    }
  }
  const [error, setError] = useState<unknown>(null)

  useEffect(() => {
    let mounted = true
    call<Spec[]>('specs')
      .then((list) => {
        if (!mounted) return
        setSpecs(list)
        setSpec(list[0]?.id ?? null)
      })
      .catch((caught) => setError(caught))
    return () => {
      mounted = false
    }
  }, [call])

  const pick = async () => {
    const picked = await host.dialog.openFile([{ name: 'JPEG/PNG', extensions: ['jpg', 'jpeg', 'png', 'webp'] }])
    if (picked) setPath(picked)
  }

  const compose = async () => {
    if (!spec || !path.trim() || pending) return
    setPending(true)
    setError(null)
    try {
      setOut(
        await call<ComposeOut>('compose', {
          spec,
          imagePath: path.trim(),
          background: background.trim() || undefined,
          layout,
          threshold,
        }),
      )
    } catch (caught) {
      setError(caught)
    } finally {
      setPending(false)
    }
  }

  return (
    <div className="flex h-full min-h-0 flex-col gap-3">
      <Panel icon={<IdCard />} title={t('api.compose.summary')} bodyClassName="space-y-2 p-3" extra={pending && <Spinner className="size-3.5" />}>
        <div className="flex flex-wrap gap-1.5">
          {specs?.map((item) => (
            <button
              key={item.id}
              type="button"
              onClick={() => setSpec(item.id)}
              className={
                spec === item.id
                  ? 'rounded-full bg-primary-soft px-3 py-1 text-xs font-medium text-primary-fg'
                  : 'rounded-full border border-border px-3 py-1 text-xs text-fg-muted hover:text-fg'
              }
            >
              {t(`specs.${item.id}`)}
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
              aria-label={t('ui.background')}
              className="w-24 rounded-control border border-border bg-surface px-2 py-1 font-mono text-xs text-fg outline-none focus-visible:ring-2 focus-visible:ring-ring"
            />
          </label>
          <label className="flex items-center gap-1.5 text-xs text-fg-muted">
            {t('ui.threshold')}
            <input type="range" min={10} max={120} value={threshold} onChange={(event) => setThreshold(Number(event.target.value))} className="accent-primary" aria-label={t('ui.threshold')} />
            <span className="w-8 tabular-nums">{threshold}</span>
          </label>
          <label className="flex items-center gap-1.5 text-xs text-fg-muted">
            <input type="checkbox" checked={layout} onChange={(event) => setLayout(event.target.checked)} className="accent-primary" />
            {t('ui.layout')}
          </label>
          <Button size="sm" onClick={compose} disabled={pending || !spec || !path.trim()} className="ml-auto">
            {t('ui.compose')}
          </Button>
        </div>
        {error ? <p className="text-xs text-danger">{errorMessage(error)}</p> : null}
        <p className="text-[11px] text-fg-subtle">{t('ui.corpusNote')}</p>
      </Panel>
      <Panel icon={<IdCard />} title={out ? `${out.width}×${out.height} · ${t('ui.replaced', { count: out.replacedPercent.toFixed(0) })}` : t('ui.compose')} className="min-h-0 flex-1" bodyClassName="flex min-h-0 flex-col items-center gap-2 overflow-auto p-3">
        {out ? (
          <>
            <div className="flex gap-2">
              <Button size="sm" variant="secondary" onClick={() => void download(out.png, `id-photo-${out.spec}.png`)}>
                <Download />
                {t('ui.download')}
              </Button>
              {out.layoutPng && (
                <Button size="sm" variant="secondary" onClick={() => void download(out.layoutPng!, `id-photo-layout.png`)}>
                  <Download />
                  {t('ui.downloadLayout')}
                </Button>
              )}
            </div>
            <img src={out.png} alt={out.spec} className="max-h-64 rounded-control border border-border" />
            {out.layoutPng && <img src={out.layoutPng} alt="layout" className="max-h-56 rounded-control border border-border" />}
          </>
        ) : (
          <p className="text-xs text-fg-subtle">{t('ui.empty')}</p>
        )}
      </Panel>
    </div>
  )
}
