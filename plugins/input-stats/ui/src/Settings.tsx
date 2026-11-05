import { useState } from 'react'
import { Button, Modal, Panel, Switch } from '@toolforge/ui'
import { usePlugin } from '@toolforge/plugin-ui-sdk'
import { EyeOff, Lock, Settings2, ShieldCheck, Trash2, X } from 'lucide-react'
import type { Status } from './types'

export function Settings({
  status,
  onEnable,
  onPermission,
  onInclude,
  onClear,
  onBreakAfter,
}: {
  status: Status
  onEnable: (enabled: boolean) => void
  onPermission: () => void
  onInclude: (id: string) => void
  onClear: () => Promise<void>
  onBreakAfter: (minutes: number) => void
}) {
  const { t } = usePlugin()
  const [draft, setDraft] = useState(String(status.breakAfterMinutes))
  const [confirm, setConfirm] = useState(false)
  const [clearing, setClearing] = useState(false)

  return (
    <div className="flex max-w-3xl flex-col gap-4">
      <Panel title={t('settings.title')} icon={<Settings2 />}>
        <div className="flex items-center gap-4 border-b border-border px-4 py-3">
          <div className="min-w-0 flex-1">
            <div className="text-[13px] font-medium text-fg">{t('settings.enable')}</div>
            <div className="text-xs text-fg-muted">{t('settings.enableHint')}</div>
          </div>
          <Switch checked={status.enabled} onCheckedChange={onEnable} disabled={!!status.unsupported} />
        </div>
        <div className="flex items-center gap-4 border-b border-border px-4 py-3">
          <div className="min-w-0 flex-1">
            <div className="text-[13px] font-medium text-fg">{t('settings.break')}</div>
            <div className="text-xs text-fg-muted">{t('settings.breakHint')}</div>
            {status.sessionSecs > 0 && (
              <div className="mt-1 text-xs text-fg-muted">
                {t('settings.sessionNow', { count: Math.floor(status.sessionSecs / 60) })}
                {status.sessionsToday > 0 && ` · ${t('settings.sessionsToday', { count: status.sessionsToday })}`}
              </div>
            )}
            {status.shouldBreak && (
              <div className="mt-1 text-xs font-medium text-warning">{t('settings.breakNow')}</div>
            )}
          </div>
          <div className="flex shrink-0 items-center gap-1.5">
            <input
              type="number"
              min={0}
              max={180}
              value={draft}
              onChange={(event) => setDraft(event.target.value)}
              disabled={status.shouldBreak}
              className="w-16 rounded-control border border-border bg-surface px-2 py-1 text-xs text-fg outline-none focus-visible:ring-2 focus-visible:ring-ring"
              aria-label={t('settings.break')}
            />
            <Button
              size="sm"
              variant="secondary"
              onClick={() => onBreakAfter(Number(draft) || 0)}
              disabled={status.shouldBreak || Number(draft) === status.breakAfterMinutes}
            >
              {t('settings.breakSave')}
            </Button>
          </div>
        </div>
        {status.permission !== 'not_required' && (
          <div className="flex items-center gap-4 px-4 py-3">
            <div className="min-w-0 flex-1">
              <div className="text-[13px] font-medium text-fg">{t('settings.permission')}</div>
              <div className="text-xs text-fg-muted">
                {status.permission === 'granted' ? t('settings.permissionGranted') : t('settings.permissionHint')}
              </div>
            </div>
            {status.permission === 'granted' ? (
              <span className="flex items-center gap-1 text-xs text-success">
                <ShieldCheck className="size-3.5" />
                {t('settings.granted')}
              </span>
            ) : (
              <Button size="sm" onClick={onPermission}>
                {t('settings.grant')}
              </Button>
            )}
          </div>
        )}
      </Panel>

      <Panel title={t('settings.excluded')} icon={<EyeOff />}>
        {status.excluded.length === 0 ? (
          <p className="px-4 py-4 text-xs text-fg-muted">{t('settings.excludedEmpty')}</p>
        ) : (
          <ul className="flex flex-wrap gap-2 p-3">
            {status.excluded.map((app) => (
              <li key={app.id} className="flex items-center gap-1 rounded-control border border-border bg-surface-2 py-0.5 pr-0.5 pl-2 text-xs text-fg">
                {app.name}
                <Button variant="ghost" size="icon-sm" aria-label={t('settings.include', { name: app.name })} onClick={() => onInclude(app.id)}>
                  <X />
                </Button>
              </li>
            ))}
          </ul>
        )}
      </Panel>

      <Panel title={t('settings.privacy')} icon={<Lock />}>
        <ul className="flex list-disc flex-col gap-1.5 py-3 pr-4 pl-8 text-xs text-fg-muted">
          {(t('privacy', { returnObjects: true }) as string[]).map((line) => (
            <li key={line}>{line}</li>
          ))}
        </ul>
        <div className="flex items-center gap-4 border-t border-border px-4 py-3">
          <div className="min-w-0 flex-1">
            <div className="text-[13px] font-medium text-fg">{t('settings.clear')}</div>
            <div className="text-xs text-fg-muted">{t('settings.clearHint')}</div>
          </div>
          <Button size="sm" variant="outline" onClick={() => setConfirm(true)}>
            <Trash2 />
            {t('settings.clear')}
          </Button>
        </div>
      </Panel>

      <Modal
        open={confirm}
        onOpenChange={setConfirm}
        size="sm"
        title={t('settings.clearTitle')}
        description={t('settings.clearConfirm')}
        footer={
          <>
            <Button variant="ghost" onClick={() => setConfirm(false)}>
              {t('cancel')}
            </Button>
            <Button
              variant="danger"
              loading={clearing}
              onClick={() => {
                setClearing(true)
                onClear().finally(() => {
                  setClearing(false)
                  setConfirm(false)
                })
              }}
            >
              {t('settings.clearAction')}
            </Button>
          </>
        }
      />
    </div>
  )
}
