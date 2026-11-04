import { useState } from 'react'
import { Badge, Button, Checkbox, Input, Panel, Spinner } from '@toolforge/ui'
import { usePlugin } from '@toolforge/plugin-ui-sdk'
import { Baby, Sparkles } from 'lucide-react'

interface GivenChar {
  char: string
  pinyin: string
  tone: number
  meaning: string
  wuxing: string
  strokes: number
}
interface Candidate {
  name: string
  pinyin: string
  score: number
  reasons: string[]
  chars: GivenChar[]
}
interface GenerateOut {
  surname: string
  candidates: Candidate[]
  corpus: number
}

export default function NameGenerator() {
  const { call, t, errorMessage } = usePlugin()
  const [surname, setSurname] = useState('王') // tf-allow: 默认值
  const [expectation, setExpectation] = useState('晨,安') // tf-allow: 默认值
  const [gender, setGender] = useState<'male' | 'female' | 'neutral'>('neutral')
  const [generational, setGenerational] = useState('') // tf-allow: 默认值
  const [avoid, setAvoid] = useState('') // tf-allow: 默认值
  const [single, setSingle] = useState(false)
  const [folk, setFolk] = useState(false)
  const [out, setOut] = useState<GenerateOut | null>(null)
  const [pending, setPending] = useState(false)
  const [error, setError] = useState<unknown>(null)

  const run = async () => {
    if (!surname.trim() || pending) return
    setPending(true)
    setError(null)
    try {
      setOut(
        await call<GenerateOut>('generate', {
          surname: surname.trim(),
          expectation: expectation.trim() || undefined,
          gender,
          generational: generational.trim() || undefined,
          avoid: avoid.trim() || undefined,
          single,
          folk,
        }),
      )
    } catch (caught) {
      setError(caught)
    } finally {
      setPending(false)
    }
  }

  const fieldLabel = 'text-xs font-medium text-fg-muted'

  return (
    <div className="flex h-full min-h-0 flex-col gap-3">
      <Panel icon={<Baby />} title={t('api.generate.summary')} bodyClassName="space-y-2 p-3" extra={pending && <Spinner className="size-3.5" />}>
        <div className="grid grid-cols-2 gap-2">
          <div className="space-y-1">
            <p className={fieldLabel}>{t('ui.surname')}</p>
            <Input value={surname} onChange={(event) => setSurname(event.target.value)} aria-label={t('ui.surname')} />
          </div>
          <div className="space-y-1">
            <p className={fieldLabel}>{t('ui.expectation')}</p>
            <Input value={expectation} onChange={(event) => setExpectation(event.target.value)} aria-label={t('ui.expectation')} />
          </div>
          <div className="space-y-1">
            <p className={fieldLabel}>{t('ui.generational')}</p>
            <Input value={generational} onChange={(event) => setGenerational(event.target.value)} aria-label={t('ui.generational')} />
          </div>
          <div className="space-y-1">
            <p className={fieldLabel}>{t('ui.avoid')}</p>
            <Input value={avoid} onChange={(event) => setAvoid(event.target.value)} aria-label={t('ui.avoid')} />
          </div>
        </div>
        <div className="flex flex-wrap items-center gap-2">
          {(['male', 'female', 'neutral'] as const).map((option) => (
            <button
              key={option}
              type="button"
              onClick={() => setGender(option)}
              className={
                gender === option
                  ? 'rounded-full bg-primary-soft px-3 py-1 text-xs font-medium text-primary-fg'
                  : 'rounded-full border border-border px-3 py-1 text-xs text-fg-muted hover:text-fg'
              }
            >
              {t(`ui.${option}`)}
            </button>
          ))}
          <label className="flex items-center gap-1.5 text-xs text-fg-muted">
            <Checkbox checked={single} onCheckedChange={(checked) => setSingle(checked === true)} />
            {t('ui.single')}
          </label>
          <label className="flex items-center gap-1.5 text-xs text-fg-muted">
            <Checkbox checked={folk} onCheckedChange={(checked) => setFolk(checked === true)} />
            {t('ui.folk')}
          </label>
          <Button size="sm" onClick={run} disabled={pending || !surname.trim()} className="ml-auto">
            <Sparkles />
            {t('ui.generate')}
          </Button>
        </div>
        {error ? (
          <p className="text-xs text-danger">{errorMessage(error)}</p>
        ) : null}
      </Panel>
      <Panel icon={<Baby />} title={t('ui.candidates', { count: out?.candidates.length ?? 0 })} className="min-h-0 flex-1" bodyClassName="min-h-0 overflow-auto space-y-2 p-3">
        {out?.candidates.length ? (
          out.candidates.map((candidate, index) => (
            <div key={candidate.name} className="border-t border-border py-1.5 first:border-t-0 first:pt-0">
              <p className="flex items-center gap-2">
                <span className="text-sm font-semibold text-fg">{candidate.name}</span>
                <span className="font-mono text-[11px] text-fg-subtle">{candidate.pinyin}</span>
                <Badge variant={candidate.score >= 85 ? 'success' : candidate.score >= 70 ? 'primary' : 'neutral'} className="ml-auto">
                  {t('ui.score')} {candidate.score}
                </Badge>
              </p>
              <p className="mt-0.5 flex flex-wrap gap-1">
                {candidate.reasons.map((reason) => (
                  <Badge key={reason} variant="info">{t(reason)}</Badge>
                ))}
              </p>
              <p className="mt-0.5 text-[11px] text-fg-muted">
                {candidate.chars.map((char) => (
                  <span key={char.char} className="mr-2 inline-block">
                    {char.char} · {t('ui.strokes', { count: char.strokes })} · {char.wuxing} · {char.meaning}
                  </span>
                ))}
              </p>
            </div>
          ))
        ) : (
          <p className="text-xs text-fg-subtle">{t('ui.empty')}</p>
        )}
      </Panel>
    </div>
  )
}
