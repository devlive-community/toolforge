import type { ReactNode } from 'react'
import { Badge, Button, cn } from '@toolforge/ui'
import { useCopy, usePlugin } from '@toolforge/plugin-ui-sdk'
import { useTranslation } from 'react-i18next'
import { Braces, CalendarClock, Copy, EyeOff, Globe, Server, ShieldCheck, Store, UserRound } from 'lucide-react'
import { SOON_DAYS, expiry, statusKey, statusTone } from './logic.ts'
import type { Contact, DomainInfo, Lookup, Party, TldInfo } from './types.ts'

export function useDate() {
  const { i18n } = useTranslation()
  return (value: string | null | undefined) => {
    if (!value) return null
    const at = new Date(value)
    return Number.isNaN(at.getTime()) ? value : at.toLocaleDateString(i18n.language, { year: 'numeric', month: 'short', day: 'numeric' })
  }
}

export function ExpiryBadge({ expiration, now }: { expiration: string | null; now: number }) {
  const { t } = usePlugin()
  const state = expiry(expiration, now)
  if (state.kind === 'unknown') return <Badge>{t('expiry.unknown')}</Badge>
  if (state.kind === 'expired') return <Badge variant="danger">{t('expiry.expired', { count: state.days })}</Badge>
  return <Badge variant={state.days <= SOON_DAYS ? 'warning' : 'success'}>{t('expiry.left', { count: state.days })}</Badge>
}

export function StatusBadge({ status }: { status: string }) {
  const { t } = usePlugin()
  const tone = statusTone(status)
  return (
    <Badge variant={tone === 'neutral' ? 'neutral' : tone} title={status}>
      {t(`status.${statusKey(status)}`, { defaultValue: status })}
    </Badge>
  )
}

function Section({ icon, title, children, className }: { icon: ReactNode; title: string; children: ReactNode; className?: string }) {
  return (
    <section className={cn('min-w-0 rounded-control border border-border p-3', className)}>
      <h3 className="mb-2 flex items-center gap-1.5 text-xs font-medium text-fg-muted [&>svg]:size-3.5">
        {icon}
        {title}
      </h3>
      {children}
    </section>
  )
}

function Row({ label, value }: { label: string; value: ReactNode }) {
  return (
    <div className="flex min-w-0 gap-3 py-0.5 text-[13px]">
      <span className="w-24 shrink-0 text-fg-subtle">{label}</span>
      <span className="min-w-0 flex-1 break-words text-fg" data-selectable>
        {value}
      </span>
    </div>
  )
}

function PartyBadge({ by }: { by: Party }) {
  const { t } = usePlugin()
  return <Badge variant={by === 'registry' ? 'info' : 'primary'}>{t(`party.${by}`)}</Badge>
}

function ContactView({ contact }: { contact: Contact }) {
  const { t } = usePlugin()
  const placeholder = (field: string) => contact.placeholders.includes(field)
  const value = (field: 'name' | 'organization' | 'email', text: string | null) =>
    placeholder(field) ? (
      <span className="inline-flex items-center gap-1 text-fg-muted">
        <EyeOff className="size-3.5" />
        {t('privacy.placeholder', { party: t(`party.${contact.by}`) })}
      </span>
    ) : (
      text
    )
  const rows = [
    ['name', value('name', contact.name)],
    ['organization', value('organization', contact.organization)],
    ['email', value('email', contact.email)],
    ['phone', contact.phone],
    ['country', contact.country],
  ].filter(([, v]) => v) as [string, ReactNode][]
  return (
    <div className="rounded-control bg-surface-2 p-2.5">
      <div className="mb-1 flex flex-wrap items-center gap-1.5">
        <span className="text-[13px] font-medium text-fg">{t(`role.${contact.role}`, { defaultValue: contact.role })}</span>
        <PartyBadge by={contact.by} />
        {contact.remarksRedacted && <Badge variant="warning">{t('privacy.remarks')}</Badge>}
      </div>
      {rows.length > 0 ? rows.map(([field, v]) => <Row key={field} label={t(`contact.${field}`)} value={v} />) : <p className="text-xs text-fg-subtle">{t('contact.none')}</p>}
    </div>
  )
}

function RawJson({ items }: { items: { label: string; json: unknown }[] }) {
  const { t } = usePlugin()
  const { copy } = useCopy()
  return (
    <Section icon={<Braces />} title={t('raw.title')}>
      {items.map((item) => (
        <details key={item.label} className="group rounded-control border border-border">
          <summary className="flex cursor-pointer items-center justify-between gap-2 px-2.5 py-1.5 text-xs text-fg-muted">
            <span className="truncate">{item.label}</span>
            <Button
              size="icon-sm"
              variant="ghost"
              aria-label={t('raw.copy')}
              onClick={(event) => {
                event.preventDefault()
                void copy(JSON.stringify(item.json, null, 2))
              }}
            >
              <Copy />
            </Button>
          </summary>
          <pre className="max-h-80 overflow-auto border-t border-border p-2.5 font-mono text-[11.5px] leading-relaxed text-fg" data-selectable>
            {JSON.stringify(item.json, null, 2)}
          </pre>
        </details>
      ))}
    </Section>
  )
}

function Found({ info, now }: { info: DomainInfo; now: number }) {
  const { t, errorMessage } = usePlugin()
  const date = useDate()
  const registrar = info.registrar
  return (
    <div className="grid grid-cols-[repeat(auto-fill,minmax(300px,1fr))] gap-3">
      <Section icon={<CalendarClock />} title={t('section.dates')}>
        <Row label={t('date.registration')} value={date(info.events.registration) ?? '—'} />
        <Row
          label={t('date.expiration')}
          value={
            <span className="inline-flex flex-wrap items-center gap-1.5">
              {date(info.events.expiration) ?? t('expiry.notPublished')}
              <ExpiryBadge expiration={info.events.expiration} now={now} />
            </span>
          }
        />
        <Row label={t('date.lastChanged')} value={date(info.events.lastChanged) ?? '—'} />
        <Row label={t('date.lastRdapUpdate')} value={date(info.events.lastRdapUpdate) ?? '—'} />
      </Section>
      <Section icon={<Store />} title={t('section.registrar')}>
        {registrar ? (
          <>
            <Row label={t('registrar.name')} value={registrar.name ?? '—'} />
            {registrar.ianaId && <Row label={t('registrar.ianaId')} value={registrar.ianaId} />}
            {registrar.abuseEmail && <Row label={t('registrar.abuseEmail')} value={registrar.abuseEmail} />}
            {registrar.abusePhone && <Row label={t('registrar.abusePhone')} value={registrar.abusePhone} />}
          </>
        ) : (
          <p className="text-xs text-fg-subtle">{t('registrar.none')}</p>
        )}
      </Section>
      <Section icon={<ShieldCheck />} title={t('section.status')}>
        <div className="flex flex-wrap gap-1.5">{info.statuses.length > 0 ? info.statuses.map((s) => <StatusBadge key={s} status={s} />) : <span className="text-xs text-fg-subtle">{'—'}</span>}</div>
      </Section>
      <Section icon={<Server />} title={t('section.dns')}>
        {info.nameservers.map((ns) => (
          <p key={ns} className="font-mono text-[12.5px] text-fg" data-selectable>
            {ns}
          </p>
        ))}
        {info.nameservers.length === 0 && <p className="text-xs text-fg-subtle">{'—'}</p>}
        <p className="mt-2 text-xs text-fg-muted">{info.dnssec === null ? t('dnssec.unknown') : info.dnssec ? t('dnssec.signed') : t('dnssec.unsigned')}</p>
      </Section>
      <Section icon={<UserRound />} title={t('section.contacts')} className="col-span-full">
        {info.contacts.length > 0 ? (
          <div className="grid grid-cols-[repeat(auto-fill,minmax(260px,1fr))] gap-2">
            {info.contacts.map((contact, index) => (
              <ContactView key={`${contact.by}-${contact.role}-${index}`} contact={contact} />
            ))}
          </div>
        ) : (
          <p className="text-xs text-fg-subtle">{t('contact.noneListed')}</p>
        )}
      </Section>
      <Section icon={<EyeOff />} title={t('section.privacy')} className="col-span-full">
        {info.redactions.length > 0 ? (
          <ul className="space-y-1">
            {info.redactions.map((r, index) => (
              <li key={`${r.by}-${r.field}-${index}`} className="flex flex-wrap items-center gap-1.5 text-[13px] text-fg">
                <PartyBadge by={r.by} />
                <span>{t('privacy.redactedBy', { field: r.field, party: t(`party.${r.by}`) })}</span>
                {r.method && <Badge>{t(`method.${r.method}`, { defaultValue: r.method })}</Badge>}
                {r.reason && <span className="text-xs text-fg-subtle">{r.reason}</span>}
              </li>
            ))}
          </ul>
        ) : (
          <p className="text-xs text-fg-subtle">{t('privacy.noneDeclared')}</p>
        )}
        <p className="mt-2 text-xs text-fg-subtle">{t('privacy.hint')}</p>
      </Section>
      <Section icon={<Globe />} title={t('section.sources')} className="col-span-full">
        {info.sources.map((source) => (
          <p key={source.url} className="flex flex-wrap items-center gap-1.5 text-xs text-fg-muted">
            <PartyBadge by={source.by} />
            <span className="break-all font-mono" data-selectable>
              {source.url}
            </span>
            {source.error && <span className="text-danger">{errorMessage({ code: source.error, params: {} })}</span>}
          </p>
        ))}
      </Section>
      <div className="col-span-full">
        <RawJson items={info.raw.map((r) => ({ label: `${t(`party.${r.by}`)} · ${r.url}`, json: r.json }))} />
      </div>
    </div>
  )
}

function NoRdap({ tld }: { tld: TldInfo }) {
  const { t } = usePlugin()
  const date = useDate()
  return (
    <div className="space-y-3">
      <p className="rounded-control bg-warning-soft px-3 py-2 text-[13px] text-warning">{t('noRdap.notice', { tld: tld.tld })}</p>
      <div className="grid grid-cols-[repeat(auto-fill,minmax(300px,1fr))] gap-3">
        <Section icon={<Store />} title={t('noRdap.registry')}>
          <Row label={t('noRdap.manager')} value={tld.manager ?? '—'} />
          <Row label={t('noRdap.registrationUrl')} value={tld.registrationUrl ?? '—'} />
          <Row label={t('noRdap.registered')} value={date(tld.registered) ?? '—'} />
          <Row label={t('date.lastChanged')} value={date(tld.lastChanged) ?? '—'} />
        </Section>
        <Section icon={<Server />} title={t('noRdap.dns')}>
          {tld.nameservers.map((ns) => (
            <p key={ns} className="font-mono text-[12.5px] text-fg" data-selectable>
              {ns}
            </p>
          ))}
          <p className="mt-2 text-xs text-fg-muted">{tld.dnssec === null ? t('dnssec.unknown') : tld.dnssec ? t('dnssec.signed') : t('dnssec.unsigned')}</p>
        </Section>
      </div>
      <RawJson items={[{ label: `IANA · ${tld.tld}`, json: tld.raw }]} />
    </div>
  )
}

export function ResultCard({ lookup, now }: { lookup: Lookup; now: number }) {
  const { t } = usePlugin()
  const { result } = lookup
  return (
    <div className="space-y-3">
      <div className="flex flex-wrap items-center gap-2">
        <h2 className="text-lg font-semibold text-fg" data-selectable>
          {lookup.unicode ?? lookup.domain}
        </h2>
        {lookup.unicode && <span className="font-mono text-xs text-fg-subtle">{lookup.domain}</span>}
        {result.kind === 'found' && <Badge variant="success">{t('outcome.found')}</Badge>}
        {result.kind === 'found' && <ExpiryBadge expiration={result.info.events.expiration} now={now} />}
        {result.kind === 'notFound' && <Badge variant="info">{t('outcome.notFound')}</Badge>}
        {result.kind === 'noRdap' && <Badge variant="warning">{t('outcome.noRdap')}</Badge>}
      </div>
      {result.kind === 'found' && <Found info={result.info} now={now} />}
      {result.kind === 'notFound' && <p className="text-[13px] text-fg-muted">{t('outcome.notFoundHint', { server: result.server })}</p>}
      {result.kind === 'noRdap' && <NoRdap tld={result.tld} />}
    </div>
  )
}
