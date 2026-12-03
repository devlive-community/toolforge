import { useRef } from 'react'
import { usePlugin, usePluginState } from '@toolforge/plugin-ui-sdk'
import { cached, remember } from './logic.ts'
import type { Bootstrap, BootstrapCache, Lookup, LookupCache, Plan } from './types.ts'

/**
 * 引导文件与查询结果的本地缓存。引导文件每次打开工具后首次查询时用条件请求确认一次：
 * 没有变化时服务器回 304，不重复下载；请求失败但有旧缓存时继续用旧的。
 */
export function useRdap() {
  const { call } = usePlugin()
  const [bootstrap, setBootstrap] = usePluginState<BootstrapCache | null>('bootstrap', null)
  const [cache, setCache] = usePluginState<LookupCache>('cache', {})
  const checked = useRef<Promise<BootstrapCache> | null>(null)

  const services = () => {
    checked.current ??= (async () => {
      const current = bootstrap
      try {
        const fresh = await call<Bootstrap>('bootstrap', { etag: current?.etag ?? null, lastModified: current?.lastModified ?? null })
        const next: BootstrapCache =
          fresh.notModified && current
            ? { ...current, checkedAt: Date.now() }
            : { services: fresh.services, etag: fresh.etag, lastModified: fresh.lastModified, publication: fresh.publication, checkedAt: Date.now() }
        setBootstrap(next)
        return next
      } catch (error) {
        checked.current = null
        if (current && current.services.length > 0) return current
        throw error
      }
    })()
    return checked.current.then((b) => b.services)
  }

  const plan = async (input: string) => call<Plan>('plan', { input, services: await services() })

  /** 查询一个已整理好的域名；refresh 为真时跳过缓存 */
  const lookup = async (domain: string, options: { refresh?: boolean; followRegistrar: boolean }) => {
    if (!options.refresh) {
      const hit = cached(cache, domain, Date.now())
      if (hit) return { lookup: hit, fromCache: true }
    }
    const result = await call<Lookup>('lookup', { domain, services: await services(), followRegistrar: options.followRegistrar })
    setCache((prev) => remember(prev, result, Date.now()))
    return { lookup: result, fromCache: false }
  }

  return { bootstrap, plan, lookup, cache }
}
