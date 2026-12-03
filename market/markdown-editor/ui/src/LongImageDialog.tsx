import { useState } from 'react'
import { Button, Modal, NumberInput, SegmentedControl, Spinner, toast } from '@toolforge/ui'
import { host, usePlugin, usePluginState } from '@toolforge/plugin-ui-sdk'
import { Copy, ImageDown } from 'lucide-react'
import { LongImageTooTall, renderLongImage, toDataUri, type LongImage } from './longImage'
import { DEFAULT_OPTIONS, MARGIN_RANGE, WIDTH_RANGE, normalizeOptions, type ImageScale, type ImageTheme, type LongImageOptions } from './longImagePlan'

export interface LongImageDialogProps {
  open: boolean
  onOpenChange: (open: boolean) => void
  source: string
  /** 文件名与导出文档标题 */
  title: string | undefined
  fileName: string
}

type Busy = 'save' | 'copy' | null

/** 应用 0.2.6 起提供图片剪贴板；更早的应用里 SDK 没有这个方法，不显示复制按钮 */
const canCopyImage = () => typeof (host.clipboard as { writeImage?: unknown }).writeImage === 'function'

/** 导出长图：设置项固定高度一次显示完整，生成期间用遮罩提示，避免弹窗内容跳动 */
export function LongImageDialog({ open, onOpenChange, source, title, fileName }: LongImageDialogProps) {
  const { t, call, errorMessage } = usePlugin()
  const [stored, setStored] = usePluginState<LongImageOptions>('longImage', DEFAULT_OPTIONS)
  const options = normalizeOptions(stored)
  const [busy, setBusy] = useState<Busy>(null)
  const update = (patch: Partial<LongImageOptions>) => setStored(normalizeOptions({ ...options, ...patch }))

  const generate = async (): Promise<LongImage | null> => {
    const { html } = await call<{ html: string }>('export_html', { source, title })
    try {
      const image = await renderLongImage(html, options, document.documentElement.classList.contains('dark'))
      if (image.scale < options.scale) toast.info(t('longImage.scaled', { scale: image.scale }))
      return image
    } catch (error) {
      if (error instanceof LongImageTooTall) {
        toast.error(t('longImage.tooTall', { height: error.height }))
        return null
      }
      throw error
    }
  }

  const act = async (kind: Exclude<Busy, null>, action: () => Promise<boolean>) => {
    setBusy(kind)
    try {
      if (await action()) onOpenChange(false)
    } catch (error) {
      toast.error(error instanceof Error && !('code' in error) ? t('longImage.failed', { detail: error.message }) : errorMessage(error))
    } finally {
      setBusy(null)
    }
  }

  const save = () =>
    act('save', async () => {
      const path = await host.dialog.saveFile(`${fileName}.png`, [{ name: 'PNG', extensions: ['png'] }])
      if (!path) return false
      const image = await generate()
      if (!image) return false
      await call('save_image', { dataUri: await toDataUri(image.png), path })
      toast.success(t('longImage.saved', { name: path.split(/[\\/]/).pop() ?? path }))
      return true
    })

  const copy = () =>
    act('copy', async () => {
      const image = await generate()
      if (!image) return false
      await host.clipboard.writeImage(new Uint8Array(await image.png.arrayBuffer()))
      toast.success(t('longImage.copied'))
      return true
    })

  const themes: { value: ImageTheme; label: string }[] = [
    { value: 'app', label: t('longImage.themeApp') },
    { value: 'light', label: t('longImage.themeLight') },
    { value: 'dark', label: t('longImage.themeDark') },
  ]
  const scales: { value: `${ImageScale}`; label: string }[] = [
    { value: '1', label: '1x' },
    { value: '2', label: '2x' },
    { value: '3', label: '3x' },
  ]

  return (
    <Modal
      open={open}
      onOpenChange={(next) => busy === null && onOpenChange(next)}
      title={t('longImage.title')}
      description={t('longImage.hint')}
      closeLabel={t('longImage.close')}
      size="sm"
      footer={
        <>
          {canCopyImage() && (
            <Button onClick={copy} disabled={busy !== null}>
              <Copy />
              {t('longImage.copy')}
            </Button>
          )}
          <Button variant="primary" onClick={save} disabled={busy !== null}>
            <ImageDown />
            {t('longImage.save')}
          </Button>
        </>
      }
    >
      <div className="relative">
        <div className="grid grid-cols-[auto_1fr] items-center gap-x-4 gap-y-3 px-5 pb-5 text-[13px]">
          <span className="text-fg-muted">{t('longImage.width')}</span>
          <div className="flex items-center gap-2">
            <NumberInput size="sm" value={options.width} min={WIDTH_RANGE.min} max={WIDTH_RANGE.max} step={10} onValueChange={(width) => update({ width })} aria-label={t('longImage.width')} />
            <span className="text-fg-subtle">{t('longImage.px')}</span>
          </div>
          <span className="text-fg-muted">{t('longImage.margin')}</span>
          <div className="flex items-center gap-2">
            <NumberInput size="sm" value={options.margin} min={MARGIN_RANGE.min} max={MARGIN_RANGE.max} step={4} onValueChange={(margin) => update({ margin })} aria-label={t('longImage.margin')} />
            <span className="text-fg-subtle">{t('longImage.px')}</span>
          </div>
          <span className="text-fg-muted">{t('longImage.scale')}</span>
          <SegmentedControl size="sm" value={`${options.scale}`} options={scales} onValueChange={(value) => update({ scale: Number(value) as ImageScale })} aria-label={t('longImage.scale')} />
          <span className="text-fg-muted">{t('longImage.theme')}</span>
          <SegmentedControl size="sm" value={options.theme} options={themes} onValueChange={(theme) => update({ theme })} aria-label={t('longImage.theme')} />
        </div>
        {busy && (
          <div className="absolute inset-0 flex items-center justify-center gap-2 bg-elevated/85 text-[13px] text-fg">
            <Spinner />
            {t(busy === 'save' ? 'longImage.saving' : 'longImage.copying')}
          </div>
        )}
      </div>
    </Modal>
  )
}
