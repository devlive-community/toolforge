import { useState } from 'react'
import { Badge, Input, Panel, Spinner } from '@toolforge/ui'
import { CopyButton, useDebouncedCall, usePlugin } from '@toolforge/plugin-ui-sdk'
import { Languages, Repeat, Braces } from 'lucide-react'

interface CharPinyin {
  char: string
  pinyin: string[]
  polyphonic: boolean
  unknown: boolean
}
interface ToPinyinOut {
  result: string
  chars: CharPinyin[]
  unknownCount: number
  corpus: number
}
interface FromPinyinOut {
  syllable: string
  chars: CharPinyin[]
  total: number
}
interface VariableOut {
  name: string
  tokens: string[]
  style: string
}

type Tab = 'to' | 'from' | 'variable'

export default function HanziPinyin() {
  const { t, errorMessage } = usePlugin()
  const [tab, setTab] = useState<Tab>('to')
  const [text, setText] = useState('汉语拼音方案') // tf-allow: 默认值
  const [format, setFormat] = useState<'tone' | 'number' | 'plain'>('tone')
  const [polyphonic, setPolyphonic] = useState(false)
  const [syllable, setSyllable] = useState('shi') // tf-allow: 默认值
  const [phrase, setPhrase] = useState('用户名称') // tf-allow: 默认值
  const [style, setStyle] = useState<'camel' | 'pascal' | 'snake' | 'kebab' | 'upperSnake'>('camel')
  const [prefix, setPrefix] = useState('') // tf-allow: 默认值

  const toOut = useDebouncedCall<ToPinyinOut>(
    tab === 'to' && text.trim() ? 'to_pinyin' : null,
    { text, format, polyphonic },
    [text, format, polyphonic, tab],
  )
  const fromOut = useDebouncedCall<FromPinyinOut>(
    tab === 'from' && syllable.trim() ? 'from_pinyin' : null,
    { pinyin: syllable },
    [syllable, tab],
  )
  const variableOut = useDebouncedCall<VariableOut>(
    tab === 'variable' && phrase.trim() ? 'variable' : null,
    { text: phrase, style, prefix: prefix.trim() || undefined },
    [phrase, style, prefix, tab],
  )

  const tabs: { key: Tab; label: string; icon: React.ReactNode }[] = [
    { key: 'to', label: t('ui.tabTo'), icon: <Languages className="size-3.5" /> },
    { key: 'from', label: t('ui.tabFrom'), icon: <Repeat className="size-3.5" /> },
    { key: 'variable', label: t('ui.tabVariable'), icon: <Braces className="size-3.5" /> },
  ]

  return (
    <div className="flex h-full min-h-0 flex-col gap-3">
      <Panel icon={<Languages />} title={t(tab === 'to' ? 'ui.tabTo' : 'ui.tabFrom')} bodyClassName="space-y-2 p-3">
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
        {tab === 'variable' ? (
          <>
            <Input value={phrase} onChange={(event) => setPhrase(event.target.value)} aria-label={t('api.variable.text')} />
            <div className="flex flex-wrap items-center gap-1.5">
              {(['camel', 'pascal', 'snake', 'kebab', 'upperSnake'] as const).map((option) => (
                <button
                  key={option}
                  type="button"
                  onClick={() => setStyle(option)}
                  className={
                    style === option
                      ? 'rounded-full bg-primary-soft px-3 py-1 font-mono text-xs font-medium text-primary-fg'
                      : 'rounded-full border border-border px-3 py-1 font-mono text-xs text-fg-muted hover:text-fg'
                  }
                >
                  {t(`style.${option}`)}
                </button>
              ))}
              <Input value={prefix} onChange={(event) => setPrefix(event.target.value)} placeholder={t('ui.prefix')} aria-label={t('ui.prefix')} wrapperClassName="w-28" />
            </div>
          </>
        ) : tab === 'to' ? (
          <>
            <textarea
              value={text}
              onChange={(event) => setText(event.target.value)}
              aria-label={t('api.to_pinyin.text')}
              className="h-20 w-full resize-none rounded-control border border-border bg-surface p-2 text-sm text-fg outline-none focus-visible:ring-2 focus-visible:ring-ring"
            />
            <div className="flex flex-wrap items-center gap-1.5">
              {(['tone', 'number', 'plain'] as const).map((option) => (
                <button
                  key={option}
                  type="button"
                  onClick={() => setFormat(option)}
                  className={
                    format === option
                      ? 'rounded-full bg-primary-soft px-3 py-1 text-xs font-medium text-primary-fg'
                      : 'rounded-full border border-border px-3 py-1 text-xs text-fg-muted hover:text-fg'
                  }
                >
                  {t(`ui.${option}`)}
                </button>
              ))}
              <label className="flex items-center gap-1.5 text-xs text-fg-muted">
                <input type="checkbox" checked={polyphonic} onChange={(event) => setPolyphonic(event.target.checked)} className="accent-primary" />
                {t('ui.polyphonic')}
              </label>
            </div>
          </>
        ) : (
          <Input value={syllable} onChange={(event) => setSyllable(event.target.value)} aria-label={t('api.from_pinyin.pinyin')} className="font-mono" />
        )}
        {(toOut.error || fromOut.error || variableOut.error) && (
          <p className="text-xs text-danger">{errorMessage(toOut.error ?? fromOut.error ?? variableOut.error)}</p>
        )}
      </Panel>
      <Panel
        icon={<Languages />}
        title={tab === 'to' ? t('ui.tabTo') : tab === 'from' ? t('ui.tabFrom') : t('ui.tabVariable')}
        className="min-h-0 flex-1"
        bodyClassName="min-h-0 overflow-auto space-y-2 p-3"
        extra={(toOut.pending || fromOut.pending || variableOut.pending) ? <Spinner className="size-3.5" /> : null}
      >
        {tab === 'to'
          ? toOut.result && (
            <>
              <div className="flex items-center justify-between gap-2">
                <p className="min-w-0 flex-1 rounded-control bg-surface-2 p-2 text-sm text-fg">{toOut.result.result ?? toOut.result}</p>
                <CopyButton text={toOut.result.result ?? toOut.result} />
              </div>
              <div className="flex flex-wrap gap-1.5">
                {toOut.result.chars.map((entry, index) => (
                  <Badge key={index} variant={entry.unknown ? 'warning' : entry.polyphonic ? 'info' : 'neutral'} className="font-mono">
                    {entry.char} {entry.pinyin.join('/')}
                  </Badge>
                ))}
              </div>
              <p className="text-[11px] text-fg-subtle">{t('ui.corpusNote', { count: toOut.result.corpus })}</p>
            </>
          )
          : tab === 'variable'
            ? variableOut.result && (
              <>
                <div className="flex items-center justify-between gap-2">
                  <p className="min-w-0 flex-1 rounded-control bg-surface-2 p-2 font-mono text-sm text-fg">{variableOut.result.name}</p>
                  <CopyButton text={variableOut.result.name} />
                </div>
                <div className="flex flex-wrap gap-1.5">
                  {variableOut.result.tokens.map((token, index) => (
                    <Badge key={index} variant="info" className="font-mono">{token}</Badge>
                  ))}
                </div>
              </>
            )
            : fromOut.result && (
            <>
              <p className="text-xs text-fg-muted">
                {fromOut.result.syllable} · {fromOut.result.total}
              </p>
              <div className="flex flex-wrap gap-2">
                {fromOut.result.chars.map((entry, index) => (
                  <button
                    key={index}
                    type="button"
                    onClick={() => navigator.clipboard.writeText(entry.char)}
                    title={entry.pinyin.join('/')}
                    className="rounded-control border border-border p-2 text-2xl text-fg hover:bg-hover"
                  >
                    {entry.char}
                  </button>
                ))}
              </div>
            </>
          )}
      </Panel>
    </div>
  )
}
