import { useState } from 'react'
import { Badge, Button, Input, Panel, Spinner } from '@toolforge/ui'
import { CopyButton, useDebouncedCall, usePlugin } from '@toolforge/plugin-ui-sdk'
import { BookOpen, Link2, Quote } from 'lucide-react'

interface Idiom {
  idiom: string
  pinyin: string
  meaning: string
  origin: string
  example: string
  synonyms: string
  antonyms: string
}
interface IdiomOut {
  total: number
  items: Idiom[]
  corpus: string
}
interface ChainOut {
  chain: string[]
  stuckOn?: string | null
}
interface Quote {
  line: string
  author: string
  dynasty: string
  title: string
  fullText: string
}
interface QuoteOut {
  total: number
  items: Quote[]
}

type Tab = 'idiom' | 'chain' | 'quote'

export default function IdiomReference() {
  const { call, t, errorMessage } = usePlugin()
  const [tab, setTab] = useState<Tab>('idiom')
  const [query, setQuery] = useState('沧海') // tf-allow: 默认值
  const [start, setStart] = useState('当仁不让') // tf-allow: 默认值
  const [chainOut, setChainOut] = useState<ChainOut | null>(null)
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState<unknown>(null)

  const idioms = useDebouncedCall<IdiomOut>(tab === 'idiom' ? 'search_idiom' : null, { query }, [query, tab])
  const quotes = useDebouncedCall<QuoteOut>(tab === 'quote' && query.trim().length >= 2 ? 'search_quote' : null, { query }, [query, tab])

  const runChain = async () => {
    if (busy) return
    setBusy(true)
    setError(null)
    try {
      setChainOut(await call<ChainOut>('chain', { start: start.trim(), maxLength: 10 }))
    } catch (caught) {
      setError(caught)
    } finally {
      setBusy(false)
    }
  }

  const tabs: { key: Tab; label: string; icon: React.ReactNode }[] = [
    { key: 'idiom', label: t('ui.tabIdiom'), icon: <BookOpen className="size-3.5" /> },
    { key: 'chain', label: t('ui.tabChain'), icon: <Link2 className="size-3.5" /> },
    { key: 'quote', label: t('ui.tabQuote'), icon: <Quote className="size-3.5" /> },
  ]

  return (
    <div className="flex h-full min-h-0 flex-col gap-3">
      <Panel icon={<BookOpen />} title={t(tab === 'chain' ? 'ui.tabChain' : tab === 'quote' ? 'ui.tabQuote' : 'ui.tabIdiom')} bodyClassName="space-y-2 p-3">
        <div className="flex gap-1.5">
          {tabs.map((item) => (
            <button
              key={item.key}
              type="button"
              onClick={() => setTab(item.key)}
              className={
                tab === item.key
                  ? 'flex items-center gap-1 rounded-full bg-primary-soft px-3 py-1 text-xs font-medium text-primary-fg'
                  : 'flex items-center gap-1 rounded-full border border-border px-3 py-1 text-xs text-fg-muted hover:text-fg'
              }
            >
              {item.icon}
              {item.label}
            </button>
          ))}
        </div>
        {tab === 'chain' ? (
          <div className="flex gap-2">
            <Input value={start} onChange={(event) => setStart(event.target.value)} aria-label={t('api.chain.start')} wrapperClassName="min-w-0 flex-1" />
            <Button size="sm" onClick={runChain} disabled={busy || start.trim().length !== 4}>
              {busy ? <Spinner className="size-3.5" /> : <Link2 />}
              {t('ui.chain')}
            </Button>
          </div>
        ) : (
          <Input value={query} onChange={(event) => setQuery(event.target.value)} aria-label={tab === 'idiom' ? t('api.search_idiom.query') : t('api.search_quote.query')} />
        )}
        {error ? <p className="text-xs text-danger">{errorMessage(error)}</p> : null}
      </Panel>
      <Panel icon={<BookOpen />} title={tab === 'idiom' ? t('ui.corpus', { count: idioms.result?.total ?? 0 }) : tab === 'quote' ? `${t('ui.quote')} · ${quotes.result?.total ?? 0}` : t('ui.chain')} className="min-h-0 flex-1" bodyClassName="min-h-0 overflow-auto space-y-2 p-3" extra={(idioms.pending || quotes.pending) ? <Spinner className="size-3.5" /> : null}>
        {tab === 'idiom' &&
          (idioms.result?.items.length ? (
            idioms.result.items.map((entry) => (
              <div key={entry.idiom} className="border-t border-border py-1.5 first:border-t-0 first:pt-0">
                <p className="flex items-baseline gap-2">
                  <span className="text-sm font-semibold text-fg">{entry.idiom}</span>
                  <span className="font-mono text-[11px] text-fg-subtle">{entry.pinyin}</span>
                </p>
                <p className="text-xs text-fg">{t('ui.meaning')}: {entry.meaning}</p>
                <p className="text-[11px] text-fg-muted">{t('ui.origin')}: {entry.origin}</p>
                <p className="text-[11px] text-fg-muted">{t('ui.example')}: {entry.example}</p>
                <p className="text-[11px] text-fg-muted">
                  {t('ui.synonyms')}: {entry.synonyms} · {t('ui.antonyms')}: {entry.antonyms}
                </p>
              </div>
            ))
          ) : (
            <p className="text-xs text-fg-subtle">{t('ui.empty')}</p>
          ))}
        {tab === 'chain' &&
          (chainOut ? (
            <ol className="space-y-1">
              {chainOut.chain.map((idiom, index) => (
                <li key={idiom} className="flex items-center gap-2 text-sm text-fg">
                  <Badge variant={index === 0 ? 'primary' : 'neutral'}>{index + 1}</Badge>
                  {idiom}
                </li>
              ))}
            </ol>
          ) : (
            <p className="text-xs text-fg-subtle">{t('api.chain.start')}</p>
          ))}
        {chainOut?.stuckOn && <p className="text-xs text-warning">{t('ui.stuckOn', { char: chainOut.stuckOn })}</p>}
        {tab === 'quote' &&
          (quotes.result?.items.length ? (
            quotes.result.items.map((entry) => (
              <div key={entry.line} className="border-t border-border py-1.5 first:border-t-0 first:pt-0">
                <p className="text-sm font-semibold text-fg">{entry.line}</p>
                <p className="text-xs text-fg-muted">{'《'}{entry.dynasty}·{entry.author} · {entry.title}{'》'}</p>
                <p className="mt-0.5 text-xs text-fg">{entry.fullText}</p>
                <div className="mt-1">
                  <CopyButton text={`"${entry.line}"——${entry.dynasty}·${entry.author}《${entry.title}》`} label={t('ui.copyCitation')} />
                </div>
              </div>
            ))
          ) : (
            <p className="text-xs text-fg-subtle">{t('ui.empty')}</p>
          ))}
      </Panel>
    </div>
  )
}
