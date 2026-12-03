import { backoff } from './logic.ts'
import type { Lookup } from './types.ts'

export interface QueueError {
  code: string
  params?: Record<string, unknown>
}

export type JobState =
  | { status: 'pending' }
  | { status: 'running'; attempt: number }
  | { status: 'waiting'; attempt: number; delay: number }
  | { status: 'done'; lookup: Lookup }
  | { status: 'failed'; error: QueueError }

export interface QueueOptions {
  /** 不同 RDAP 主机同时进行的数量；同一主机始终只有一个请求 */
  parallelHosts: number
  maxAttempts: number
  lookup: (domain: string) => Promise<Lookup>
  onChange: (domain: string, state: JobState) => void
  signal: AbortSignal
  sleep?: (ms: number, signal: AbortSignal) => Promise<void>
  random?: () => number
}

export const DEFAULT_QUEUE = { parallelHosts: 3, maxAttempts: 5 } as const

/** 值得退避重试的错误：限流、网络故障与服务器错误；403 等其他错误不重试 */
export function retryable(error: QueueError): boolean {
  if (error.code === 'rdap.rate_limited' || error.code === 'rdap.network') return true
  if (error.code === 'rdap.failed') return Number(error.params?.status) >= 500
  return false
}

export function abortableSleep(ms: number, signal: AbortSignal): Promise<void> {
  return new Promise((resolve, reject) => {
    if (signal.aborted) return reject(signal.reason)
    const timer = setTimeout(() => {
      signal.removeEventListener('abort', onAbort)
      resolve()
    }, ms)
    const onAbort = () => {
      clearTimeout(timer)
      reject(signal.reason)
    }
    signal.addEventListener('abort', onAbort, { once: true })
  })
}

const asError = (reason: unknown): QueueError =>
  reason && typeof reason === 'object' && 'code' in reason ? (reason as QueueError) : { code: 'app.unknown', params: { detail: String(reason) } }

/**
 * 批量查询：按 RDAP 主机分道（.com 与 .net 同在 Verisign，共用一道），
 * 每道依次查询，多道并行；被限流的那一道按 Retry-After 或退避时间等待后重试。
 * 停止后不再发出新请求，已发出的请求结果照常记录。
 */
export async function runQueue(items: { domain: string; host: string }[], options: QueueOptions): Promise<void> {
  const sleep = options.sleep ?? abortableSleep
  const lanes = new Map<string, string[]>()
  for (const { domain, host } of items) {
    lanes.set(host, [...(lanes.get(host) ?? []), domain])
  }
  const pending = [...lanes.values()]

  const runLane = async (domains: string[]) => {
    for (const domain of domains) {
      for (let attempt = 1; ; attempt++) {
        if (options.signal.aborted) return
        options.onChange(domain, { status: 'running', attempt })
        try {
          options.onChange(domain, { status: 'done', lookup: await options.lookup(domain) })
          break
        } catch (reason) {
          const error = asError(reason)
          if (!retryable(error) || attempt >= options.maxAttempts) {
            options.onChange(domain, { status: 'failed', error })
            break
          }
          const retryAfter = typeof error.params?.retryAfter === 'number' ? error.params.retryAfter : null
          const delay = backoff(attempt - 1, retryAfter, options.random)
          options.onChange(domain, { status: 'waiting', attempt, delay })
          try {
            await sleep(delay, options.signal)
          } catch {
            return
          }
        }
      }
    }
  }

  const worker = async () => {
    for (let lane = pending.shift(); lane; lane = pending.shift()) await runLane(lane)
  }
  await Promise.all(Array.from({ length: Math.max(1, Math.min(options.parallelHosts, pending.length)) }, worker))
}
