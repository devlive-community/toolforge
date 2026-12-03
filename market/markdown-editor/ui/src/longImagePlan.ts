/**
 * 长图导出中不依赖 DOM 的部分：从 export_html 的完整文档里取出样式与正文、
 * 生成指定主题的样式，以及在画布尺寸上限内选择缩放倍数。
 */

export type ImageTheme = 'app' | 'light' | 'dark'
export type ImageScale = 1 | 2 | 3

export interface LongImageOptions {
  /** 图片内容宽度（CSS 像素，不含缩放） */
  width: number
  /** 四周留白 */
  margin: number
  scale: ImageScale
  theme: ImageTheme
}

export const DEFAULT_OPTIONS: LongImageOptions = { width: 720, margin: 40, scale: 2, theme: 'app' }
export const WIDTH_RANGE = { min: 320, max: 1600 } as const
export const MARGIN_RANGE = { min: 0, max: 120 } as const

/**
 * 画布上限：WebKit 与 Chromium 单边都不超过 32767 像素、总面积不超过 16384²；
 * 超出时 toBlob 直接失败，因此先按上限降低缩放倍数
 */
export const MAX_SIDE = 32767
export const MAX_AREA = 16384 * 16384

/** 从 export_html 生成的独立文档中取出样式表和正文 */
export function splitExport(html: string): { css: string; body: string } {
  const css = between(html, '<style>', '</style>')
  const body = between(html, '<article class="markdown-body">', '</article>')
  if (css === null || body === null) throw new Error('unexpected export_html output')
  return { css, body }
}

function between(text: string, open: string, close: string): string | null {
  const start = text.indexOf(open)
  const end = text.lastIndexOf(close)
  return start < 0 || end < start ? null : text.slice(start + open.length, end)
}

/**
 * 导出样式里的两套颜色变量：第一个 :root 块是浅色，
 * prefers-color-scheme: dark 媒体查询里的 :root 块是深色
 */
export function themeVariables(css: string, dark: boolean): string {
  const blocks = [...css.matchAll(/:root\s*\{([^}]*)\}/g)].map((match) => match[1])
  const declarations = (block: string | undefined) =>
    (block ?? '')
      .split(';')
      .map((part) => part.trim())
      .filter((part) => part.startsWith('--'))
  const light = declarations(blocks[0])
  // 深色只覆盖颜色，缺少的变量沿用浅色
  const chosen = dark ? [...light, ...declarations(blocks[1])] : light
  return [...chosen, `color-scheme: ${dark ? 'dark' : 'light'}`].join('; ')
}

/** 长图用的样式：页面根节点替代 body，正文宽度占满、留白按设置 */
export function imageCss(css: string, margin: number): string {
  return (
    css.replace(/(^|\n)body\s*\{/, '$1.page {') +
    `\n.page .markdown-body { max-width: none; margin: 0; padding: ${margin}px; }\n`
  )
}

/** 不超过请求倍数、且画布在上限内的最大缩放倍数；连 1 倍都放不下时返回 null */
export function planScale(width: number, height: number, scale: ImageScale): ImageScale | null {
  for (let s = scale; s >= 1; s--) {
    const w = width * s
    const h = height * s
    if (w <= MAX_SIDE && h <= MAX_SIDE && w * h <= MAX_AREA) return s as ImageScale
  }
  return null
}

/** 界面传入的设置可能来自旧版本存储，逐项校正到合法范围 */
export function normalizeOptions(value: Partial<LongImageOptions> | null | undefined): LongImageOptions {
  const clamp = (n: unknown, min: number, max: number, fallback: number) =>
    typeof n === 'number' && Number.isFinite(n) ? Math.min(max, Math.max(min, Math.round(n))) : fallback
  return {
    width: clamp(value?.width, WIDTH_RANGE.min, WIDTH_RANGE.max, DEFAULT_OPTIONS.width),
    margin: clamp(value?.margin, MARGIN_RANGE.min, MARGIN_RANGE.max, DEFAULT_OPTIONS.margin),
    scale: value?.scale === 1 || value?.scale === 2 || value?.scale === 3 ? value.scale : DEFAULT_OPTIONS.scale,
    theme: value?.theme === 'light' || value?.theme === 'dark' || value?.theme === 'app' ? value.theme : DEFAULT_OPTIONS.theme,
  }
}
