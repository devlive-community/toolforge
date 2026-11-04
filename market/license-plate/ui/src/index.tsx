import { useState } from 'react'
import { Badge, Input, Panel, Spinner } from '@toolforge/ui'
import { useDebouncedCall, usePlugin } from '@toolforge/plugin-ui-sdk'
import { Car } from 'lucide-react'

interface ParseOut {
  normalized: string
  valid: boolean
  issues: string[]
  province: string | null
  office: string | null
  kind: string
  energy: string
}

export default function LicensePlate() {
  const { t, errorMessage } = usePlugin()
  const [plate, setPlate] = useState('京A·12345') // tf-allow: 默认值
  const parse = useDebouncedCall<ParseOut>(plate.trim() ? 'parse' : null, { plate }, [plate])

  return (
    <Panel icon={<Car />} title={t('api.parse.summary')} className="min-h-0" bodyClassName="space-y-2.5 p-3" extra={parse.pending && <Spinner className="size-3.5" />}>
      <Input value={plate} onChange={(event) => setPlate(event.target.value)} placeholder={t('api.parse.plate')} aria-label={t('api.parse.plate')} />
      {parse.error ? (
        <p className="text-xs text-danger">{errorMessage(parse.error)}</p>
      ) : (
        parse.result && (
          <>
            <p className="font-mono text-2xl font-semibold text-fg">{parse.result.normalized}</p>
            <Badge variant={parse.result.valid ? 'success' : 'danger'}>
              {parse.result.valid ? t('valid') : t('invalid')}
            </Badge>
            <div className="space-y-1 text-xs">
              <p className="text-fg-muted">{t('province')}: {parse.result.province ?? '—'}</p>
              <p className="text-fg-muted">{t('office')}: {parse.result.office ?? '—'}</p>
              <p className="text-fg-muted">{t('kind')}: {t(`kinds.${parse.result.kind}`)}</p>
              <p className="text-fg-muted">{t('energy')}: {t(`energy.${parse.result.energy}`)}</p>
            </div>
            {parse.result.issues.length > 0 && (
              <div className="rounded-control bg-danger-soft p-2 text-[11px] text-danger">
                {parse.result.issues.map((issue) => <p key={issue}>{t(`issues.${issue}`)}</p>)}
              </div>
            )}
          </>
        )
      )}
    </Panel>
  )
}
