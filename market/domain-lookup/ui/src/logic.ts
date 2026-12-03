import type { Lookup, LookupCache } from './types.ts'

const DAY = 24 * 60 * 60 * 1000

/** 单个域名的结果缓存多久；之后重新查询，手动刷新总是重新查询 */
export const CACHE_TTL = 6 * 60 * 60 * 1000
/** 缓存最多保留的域名数，超出时丢弃最早的 */
export const CACHE_LIMIT = 300

export type Expiry = { kind: 'unknown' } | { kind: 'expired'; days: number } | { kind: 'active'; days: number }

/**
 * 到期状态：没有到期日期时是「未知」（如 .de 不公布），不是 0 天；
 * 已过期的显示过期天数，不显示负数倒计时
 */
export function expiry(expiration: string | null | undefined, now: number): Expiry {
  if (!expiration) return { kind: 'unknown' }
  const at = Date.parse(expiration)
  if (Number.isNaN(at)) return { kind: 'unknown' }
  if (at <= now) return { kind: 'expired', days: Math.floor((now - at) / DAY) }
  return { kind: 'active', days: Math.ceil((at - now) / DAY) }
}

/** 快到期（30 天内）时提醒 */
export const SOON_DAYS = 30

export type Tone = 'success' | 'warning' | 'danger' | 'neutral'

/** 「client transfer prohibited」→「clientTransferProhibited」，作为翻译键 */
export function statusKey(status: string): string {
  return status
    .trim()
    .toLowerCase()
    .split(/[\s_-]+/)
    .filter(Boolean)
    .map((part, index) => (index === 0 ? part : part[0].toUpperCase() + part.slice(1)))
    .join('')
}

/** 状态的提示色：赎回期、待删除为危险，暂停解析为警告，锁定类为中性 */
export function statusTone(status: string): Tone {
  const key = statusKey(status).toLowerCase()
  if (key.includes('redemption') || key.includes('pendingdelete') || key.includes('pendingrestore')) return 'danger'
  if (key.includes('hold') || key.includes('inactive') || key.includes('expired')) return 'warning'
  if (key === 'active' || key === 'ok') return 'success'
  return 'neutral'
}

/**
 * 退避时间：服务器给了 Retry-After 就照它等；否则指数退避（2s、4s、8s… 上限 60s），
 * 再乘以 0.7–1.3 的随机系数，避免同一主机的请求同时重来
 */
export function backoff(attempt: number, retryAfterSeconds: number | null | undefined, random: () => number = Math.random): number {
  if (retryAfterSeconds !== null && retryAfterSeconds !== undefined && retryAfterSeconds >= 0) return Math.min(retryAfterSeconds, 300) * 1000
  const base = Math.min(2000 * 2 ** attempt, 60_000)
  return Math.round(base * (0.7 + random() * 0.6))
}

export function cached(cache: LookupCache, domain: string, now: number): Lookup | null {
  const entry = cache[domain]
  return entry && now - entry.at < CACHE_TTL ? entry.lookup : null
}

/** 写入缓存并按时间淘汰最早的条目 */
export function remember(cache: LookupCache, lookup: Lookup, now: number): LookupCache {
  const next: LookupCache = { ...cache, [lookup.domain]: { at: now, lookup } }
  const keys = Object.keys(next)
  if (keys.length <= CACHE_LIMIT) return next
  keys.sort((a, b) => next[a].at - next[b].at)
  for (const key of keys.slice(0, keys.length - CACHE_LIMIT)) delete next[key]
  return next
}

export function csvField(value: string | number | null | undefined): string {
  const text = value === null || value === undefined ? '' : String(value)
  // 以 = + - @ 开头的值在表格软件里会被当成公式执行
  const safe = /^[=+\-@\t\r]/.test(text) ? `'${text}` : text
  return /[",\n\r]/.test(safe) ? `"${safe.replace(/"/g, '""')}"` : safe
}

export function toCsv(rows: (string | number | null | undefined)[][]): string {
  return rows.map((row) => row.map(csvField).join(',')).join('\r\n') + '\r\n'
}
