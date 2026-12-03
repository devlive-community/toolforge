import { useState } from 'react'
import { Button, Panel, Spinner, Tabs, toast } from '@toolforge/ui'
import { CopyButton, useDebouncedCall, usePlugin } from '@toolforge/plugin-ui-sdk'
import { RefreshCcw } from 'lucide-react'

interface RuleOutput {
  index: number
  source: string
  target: string
  staticRegex: string
  nginx: string
  apache: string
  iis: string
}
interface GenerateOut {
  rules: RuleOutput[]
  nginxConf: string
  apacheConf: string
  iisConf: string
}

const SAMPLE = `/product.php?id={id:d}|/product/{id}
/article.php?slug={slug}|/article/{slug}
/forum.php?fid={fid:d}&page={page:d}|/forum/{fid}-{page}` // tf-allow: 示例输入

type Conf = 'nginxConf' | 'apacheConf' | 'iisConf'

export default function UrlRewriteGenerator() {
  const { t, errorMessage } = usePlugin()
  const [text, setText] = useState(SAMPLE) // tf-allow: 默认值
  const generated = useDebouncedCall<GenerateOut>(
    text.trim() ? 'generate' : null,
    { rules: text.split('\n').map((line) => line.trim()).filter(Boolean) },
    [text],
  )
  const [tab, setTab] = useState<Conf>('nginxConf')
  const confs: { key: Conf; label: string }[] = [
    { key: 'nginxConf', label: t('ui.nginx') },
    { key: 'apacheConf', label: t('ui.apache') },
    { key: 'iisConf', label: t('ui.iis') },
  ]

  const download = () => {
    if (!generated.result) return
    const content = generated.result[tab]
    const blob = new Blob([content], { type: 'text/plain' })
    const url = URL.createObjectURL(blob)
    const anchor = document.createElement('a')
    anchor.href = url
    anchor.download = tab === 'nginxConf' ? 'rewrite.conf' : tab === 'apacheConf' ? '.htaccess' : 'web.config'
    anchor.click()
    URL.revokeObjectURL(url)
    toast.success(t('ui.saved'))
  }

  return (
    <div className="flex h-full min-h-0 flex-col gap-3">
      <Panel icon={<RefreshCcw />} title={t('ui.rules')} bodyClassName="space-y-2 p-3">
        <textarea
          value={text}
          onChange={(event) => setText(event.target.value)}
          spellCheck={false}
          aria-label={t('ui.rules')}
          placeholder={t('ui.hint')}
          className="h-24 w-full resize-none rounded-control border border-border bg-surface p-2 font-mono text-xs text-fg outline-none focus-visible:ring-2 focus-visible:ring-ring"
        />
        <p className="text-[11px] text-fg-subtle">{t('ui.hint')}</p>
      </Panel>
      <Panel
        icon={<RefreshCcw />}
        title={generated.result ? `${t('ui.generate')} · ${generated.result.rules.length}` : t('ui.generate')}
        className="min-h-0 flex-1"
        bodyClassName="min-h-0 overflow-auto space-y-2 p-3"
        extra={generated.pending && <Spinner className="size-3.5" />}
      >
        {generated.error ? (
          <p className="text-xs text-danger">{errorMessage(generated.error)}</p>
        ) : (
          generated.result && (
            <>
              <div className="flex items-center gap-2">
                <Tabs
                  value={tab}
                  onValueChange={(value) => setTab(value as Conf)}
                  items={confs.map((conf) => ({ value: conf.key, label: conf.label }))}
                  aria-label={t('ui.generate')}
                />
                <CopyButton text={generated.result[tab]} label={t('ui.copy')} />
                <Button size="sm" variant="secondary" onClick={download}>
                  {t('ui.download')}
                </Button>
              </div>
              <pre className="whitespace-pre-wrap rounded-control bg-surface-2 p-2 font-mono text-[11px] text-fg">
                {generated.result[tab]}
              </pre>
            </>
          )
        )}
      </Panel>
    </div>
  )
}
