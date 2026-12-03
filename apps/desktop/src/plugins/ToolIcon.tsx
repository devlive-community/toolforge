import { cn } from '@toolforge/ui'
import { Wrench } from 'lucide-react'
import type { Manifest } from '@toolforge/plugin-ui-sdk'
import { pluginIcon } from './modules'

/** manifest.accent → 图标底色工具类；与索引条目（MarketOnline）共用同一套颜色规则。
 *  取值须与 xtask 的 ACCENTS、ui tokens.css 的 tile-* 保持一致 */
export const accentTiles: Record<string, string> = {
  violet: 'tile-violet',
  purple: 'tile-purple',
  indigo: 'tile-indigo',
  blue: 'tile-blue',
  sky: 'tile-sky',
  cyan: 'tile-cyan',
  teal: 'tile-teal',
  emerald: 'tile-emerald',
  green: 'tile-green',
  lime: 'tile-lime',
  yellow: 'tile-yellow',
  amber: 'tile-amber',
  orange: 'tile-orange',
  red: 'tile-red',
  rose: 'tile-rose',
  pink: 'tile-pink',
  brown: 'tile-brown',
  gray: 'tile-gray',
} as const

/** 插件图标：内置插件图标为随包分发的 SVG（使用 currentColor） */
export function ToolGlyph({ manifest, className }: { manifest: Manifest; className?: string }) {
  const svg = pluginIcon(manifest.id)
  if (!svg) return <Wrench className={className} />
  return (
    <span
      aria-hidden
      className={cn('inline-flex [&>svg]:size-full', className)}
      dangerouslySetInnerHTML={{ __html: svg }}
    />
  )
}

export function ToolTile({ manifest, size = 'md' }: { manifest: Manifest; size?: 'sm' | 'md' | 'lg' }) {
  const tile = accentTiles[manifest.accent ?? 'green'] ?? accentTiles.green
  return (
    <span
      className={cn(
        'inline-flex shrink-0 items-center justify-center text-on-tile shadow-tile',
        tile,
        size === 'lg' && 'size-16 rounded-tile',
        size === 'md' && 'size-10 rounded-[11px]',
        size === 'sm' && 'size-8 rounded-[9px]',
      )}
    >
      <ToolGlyph
        manifest={manifest}
        className={cn(size === 'lg' ? 'size-8' : size === 'md' ? 'size-5' : 'size-4')}
      />
    </span>
  )
}
