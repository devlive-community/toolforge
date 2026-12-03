import { type ImageScale, type LongImageOptions, imageCss, planScale, splitExport, themeVariables } from './longImagePlan'

export class LongImageTooTall extends Error {
  constructor(readonly height: number) {
    super(`document is ${height}px tall`)
  }
}

export interface LongImage {
  png: Blob
  width: number
  height: number
  /** 实际使用的倍数：画布放不下请求的倍数时会降低 */
  scale: ImageScale
}

const nextFrame = () => new Promise<void>((resolve) => requestAnimationFrame(() => resolve()))

/**
 * 把 export_html 的独立文档画成一张 PNG 长图。
 *
 * 先在屏幕外的 Shadow DOM 里按目标宽度排版、等图片和字体加载完再量出高度，
 * 再把同一份 DOM 序列化为 SVG foreignObject 画到画布上。SVG 必须用 data URL
 * 加载：WebKit（macOS、Linux）对 blob URL 中含 foreignObject 的图片会污染画布，
 * 之后 toBlob 抛出 SecurityError。
 */
export async function renderLongImage(exported: string, options: LongImageOptions, appDark: boolean): Promise<LongImage> {
  const { css, body } = splitExport(exported)
  const dark = options.theme === 'dark' || (options.theme === 'app' && appDark)

  const host = document.createElement('div')
  host.setAttribute('aria-hidden', 'true')
  host.style.cssText = 'position:fixed;left:-100000px;top:0;pointer-events:none;'
  const page = document.createElement('div')
  page.className = 'page'
  page.setAttribute('style', `${themeVariables(css, dark)}; width: ${options.width}px`)
  const style = document.createElement('style')
  style.textContent = imageCss(css, options.margin)
  const article = document.createElement('article')
  article.className = 'markdown-body'
  // 正文来自插件后端：原始 HTML 已转成文本、链接已过滤，与预览插入的是同一份内容
  article.innerHTML = body
  page.append(style, article)
  host.attachShadow({ mode: 'open' }).append(page)
  document.body.append(host)

  try {
    // 图表等图片解码完成、字体就绪后再量高度，避免长图被截断
    await Promise.all([...article.querySelectorAll('img')].map((img) => img.decode().catch(() => undefined)))
    await document.fonts.ready
    await nextFrame()
    const height = Math.ceil(page.getBoundingClientRect().height)
    const scale = planScale(options.width, height, options.scale)
    if (scale === null) throw new LongImageTooTall(height)

    const svg =
      `<svg xmlns="http://www.w3.org/2000/svg" width="${options.width}" height="${height}">` +
      `<foreignObject x="0" y="0" width="100%" height="100%">${new XMLSerializer().serializeToString(page)}</foreignObject></svg>`
    const image = new Image()
    image.decoding = 'sync'
    await new Promise<void>((resolve, reject) => {
      image.onload = () => resolve()
      image.onerror = () => reject(new Error('long image failed to load'))
      image.src = `data:image/svg+xml;charset=utf-8,${encodeURIComponent(svg)}`
    })
    // 图片内嵌的图表在 onload 之后才完成绘制
    await nextFrame()
    await nextFrame()

    const canvas = document.createElement('canvas')
    canvas.width = options.width * scale
    canvas.height = height * scale
    const context = canvas.getContext('2d')
    if (!context) throw new Error('canvas unavailable')
    context.scale(scale, scale)
    context.drawImage(image, 0, 0, options.width, height)
    const png = await new Promise<Blob>((resolve, reject) =>
      canvas.toBlob((blob) => (blob ? resolve(blob) : reject(new Error('png encoding failed'))), 'image/png'),
    )
    return { png, width: options.width, height, scale }
  } finally {
    host.remove()
  }
}

/** Blob → data URI，交给后端解码写文件 */
export function toDataUri(blob: Blob): Promise<string> {
  return new Promise((resolve, reject) => {
    const reader = new FileReader()
    reader.onload = () => resolve(String(reader.result))
    reader.onerror = () => reject(reader.error ?? new Error('read failed'))
    reader.readAsDataURL(blob)
  })
}
