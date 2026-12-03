import { useState } from 'react'
import { Badge, Panel, Spinner } from '@toolforge/ui'
import { useDebouncedCall, usePlugin } from '@toolforge/plugin-ui-sdk'
import { Search } from 'lucide-react'

interface Check {
  key: string
  status: string
  detail: string
}
interface AuditOut {
  checks: Check[]
  overall: string
  counts: { pass: number; warning: number; fail: number }
  internalLinks: number
  externalLinks: number
}

const SAMPLE = '<!doctype html>\n<html lang="zh-CN">\n<head>\n  <title>示例页面</title>\n  <meta name="description" content="一个用于演示 SEO 体检的页面">\n  <meta name="viewport" content="width=device-width, initial-scale=1">\n  <meta property="og:title" content="示例页面">\n  <meta property="og:description" content="一个用于演示 SEO 体检的页面">\n  <meta property="og:image" content="https://example.com/cover.png">\n  <link rel="canonical" href="https://example.com/">\n</head>\n<body>\n  <h1>示例标题</h1>\n  <a href="/about">关于</a>\n  <a href="https://example.org">外部链接</a>\n</body>\n</html>' // tf-allow: 示例输入

export default function SeoAuditor() {
  const { t, errorMessage } = usePlugin()
  const [html, setHtml] = useState(SAMPLE) // tf-allow: 默认值
  const audit = useDebouncedCall<AuditOut>(html.trim() ? 'audit' : null, { html }, [html])

  return (
    <div className="flex h-full min-h-0 flex-col gap-3">
      <Panel icon={<Search />} title={t('ui.input')} bodyClassName="p-3">
        <textarea
          value={html}
          onChange={(event) => setHtml(event.target.value)}
          spellCheck={false}
          aria-label={t('api.audit.html')}
          className="h-40 w-full resize-none rounded-control border border-border bg-surface p-2 font-mono text-[11px] text-fg outline-none focus-visible:ring-2 focus-visible:ring-ring"
        />
      </Panel>
      <Panel
        icon={<Search />}
        title={t('ui.overall', { overall: audit.result?.overall ?? '—' })}
        className="min-h-0 flex-1"
        bodyClassName="min-h-0 overflow-auto space-y-1.5 p-3"
        extra={audit.pending && <Spinner className="size-3.5" />}
      >
        {audit.error ? (
          <p className="text-xs text-danger">{errorMessage(audit.error)}</p>
        ) : (
          audit.result && (
            <>
              <div className="flex gap-1.5">
                <Badge variant="success">{t('ui.pass')}: {audit.result.counts.pass}</Badge>
                <Badge variant="warning">{t('ui.warning')}: {audit.result.counts.warning}</Badge>
                <Badge variant="danger">{t('ui.fail')}: {audit.result.counts.fail}</Badge>
              </div>
              {audit.result.checks.map((check) => (
                <div key={check.key} className="flex items-center gap-2 border-t border-border py-1.5">
                  <Badge variant={check.status === 'pass' ? 'success' : check.status === 'fail' ? 'danger' : 'warning'}>
                    {t(`checks.${check.key}`)}
                  </Badge>
                  <span className="min-w-0 flex-1 truncate text-[11px] text-fg-muted">{check.detail}</span>
                </div>
              ))}
              <p className="text-[11px] text-fg-subtle">
                {t('ui.links', { internal: audit.result.internalLinks, external: audit.result.externalLinks })}
              </p>
            </>
          )
        )}
      </Panel>
    </div>
  )
}
