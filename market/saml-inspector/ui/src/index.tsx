import { useState } from 'react'
import { Badge, Input, Panel, Spinner } from '@toolforge/ui'
import { CopyButton, useDebouncedCall, usePlugin } from '@toolforge/plugin-ui-sdk'
import { ShieldCheck } from 'lucide-react'

interface Doc {
  root: string
  id?: string | null
  version?: string | null
  issueInstant?: string | null
  destination?: string | null
  issuer?: string | null
  statusCode?: string | null
  statusMessage?: string | null
  acs?: string | null
  notBefore?: string | null
  notOnOrAfter?: string | null
  audiences: string[]
  nameId?: string | null
  sessionIndex?: string | null
  signed: boolean
}
interface Issue {
  key: string
  detail: string
}
interface DecodeOut {
  binding: string
  xml: string
  relayState?: string | null
  doc: Doc
  issues: Issue[]
}

const SAMPLE = `<samlp:Response ID="_r1" Version="2.0" IssueInstant="2026-11-04T10:00:00Z" Destination="https://sp.example.com/acs" AssertionConsumerServiceURL="https://sp.example.com/acs">
  <saml:Issuer>https://idp.example.com/metadata</saml:Issuer>
  <samlp:Status><samlp:StatusCode Value="urn:oasis:names:tc:SAML:2.0:status:Success"/></samlp:Status>
  <saml:Assertion ID="_a1">
    <saml:Conditions NotBefore="2026-11-04T09:55:00Z" NotOnOrAfter="2026-11-04T10:05:00Z">
      <saml:AudienceRestriction><saml:Audience>https://sp.example.com/metadata</saml:Audience></saml:AudienceRestriction>
    </saml:Conditions>
    <saml:Subject><saml:NameID>user@example.com</saml:NameID></saml:Subject>
  </saml:Assertion>
</samlp:Response>` // tf-allow: 示例输入

export default function SamlInspector() {
  const { t, errorMessage } = usePlugin()
  const [input, setInput] = useState(SAMPLE) // tf-allow: 默认值
  const [expectedAcs, setExpectedAcs] = useState('') // tf-allow: 默认值
  const [expectedAudience, setExpectedAudience] = useState('') // tf-allow: 默认值
  const [now, setNow] = useState('') // tf-allow: 默认值
  const decoded = useDebouncedCall<DecodeOut>(
    input.trim() ? 'decode' : null,
    {
      input,
      expectedAcs: expectedAcs.trim() || undefined,
      expectedAudience: expectedAudience.trim() || undefined,
      now: now.trim() || undefined,
    },
    [input, expectedAcs, expectedAudience, now],
  )

  const field = (label: string, value?: string | null) =>
    value ? (
      <p className="flex justify-between gap-3 border-t border-border py-1 text-xs">
        <span className="shrink-0 text-fg-muted">{label}</span>
        <span className="min-w-0 truncate font-mono text-fg" title={value}>{value}</span>
      </p>
    ) : null

  return (
    <div className="flex h-full min-h-0 flex-col gap-3">
      <Panel icon={<ShieldCheck />} title={t('ui.input')} bodyClassName="space-y-2 p-3">
        <textarea
          value={input}
          onChange={(event) => setInput(event.target.value)}
          spellCheck={false}
          aria-label={t('api.decode.input')}
          className="h-36 w-full resize-none rounded-control border border-border bg-surface p-2 font-mono text-[11px] text-fg outline-none focus-visible:ring-2 focus-visible:ring-ring"
        />
        <div className="grid grid-cols-1 gap-2">
          <Input value={expectedAcs} onChange={(event) => setExpectedAcs(event.target.value)} placeholder={t('api.decode.expectedAcs')} aria-label={t('api.decode.expectedAcs')} />
          <Input value={expectedAudience} onChange={(event) => setExpectedAudience(event.target.value)} placeholder={t('api.decode.expectedAudience')} aria-label={t('api.decode.expectedAudience')} />
          <Input value={now} onChange={(event) => setNow(event.target.value)} placeholder={t('api.decode.now')} aria-label={t('api.decode.now')} />
        </div>
      </Panel>
      <Panel
        icon={<ShieldCheck />}
        title={decoded.result ? `${t(`binding.${decoded.result.binding}`)} · ${decoded.result.doc.root}` : t('ui.input')}
        className="min-h-0 flex-1"
        bodyClassName="min-h-0 overflow-auto space-y-2 p-3"
        extra={decoded.pending && <Spinner className="size-3.5" />}
      >
        {decoded.error ? (
          <p className="text-xs text-danger">{errorMessage(decoded.error)}</p>
        ) : (
          decoded.result && (
            <>
              <div className="flex flex-wrap gap-1.5">
                <Badge variant="primary">{t(`binding.${decoded.result.binding}`)}</Badge>
                {decoded.result.doc.signed && <Badge variant="success">{t('ui.signed')}</Badge>}
                {decoded.result.relayState && <Badge>{t('ui.relayState')}: {decoded.result.relayState}</Badge>}
              </div>
              {decoded.result.issues.length === 0 ? (
                <p className="text-xs text-success">{t('ui.ok')}</p>
              ) : (
                <div>
                  <p className="text-xs font-medium text-fg-muted">{t('ui.issues')}</p>
                  {decoded.result.issues.map((issue, index) => (
                    <p key={index} className="mt-1 text-xs text-warning">
                      {t(`issue.${issue.key}`)}
                      {issue.detail && <span className="ml-1 font-mono text-[11px] text-fg-subtle">{issue.detail}</span>}
                    </p>
                  ))}
                </div>
              )}
              <div>
                <p className="text-xs font-medium text-fg-muted">{t('ui.fields')}</p>
                {field(t('ui.issuer'), decoded.result.doc.issuer)}
                {field(t('ui.acs'), decoded.result.doc.acs)}
                {field(t('ui.destination'), decoded.result.doc.destination)}
                {field(t('ui.audience'), decoded.result.doc.audiences.join(', '))}
                {field(t('ui.conditions'), [decoded.result.doc.notBefore, decoded.result.doc.notOnOrAfter].filter(Boolean).join(' ~ '))}
                {field(t('ui.nameId'), decoded.result.doc.nameId)}
                {field(t('ui.status'), decoded.result.doc.statusCode)}
                {field(t('ui.session'), decoded.result.doc.sessionIndex)}
              </div>
              <details>
                <summary className="cursor-pointer text-xs text-fg-muted">{t('ui.copyXml')}</summary>
                <pre className="mt-1 max-h-40 overflow-auto rounded-control bg-surface-2 p-2 font-mono text-[11px] text-fg">{decoded.result.xml}</pre>
                <div className="mt-1">
                  <CopyButton text={decoded.result.xml} label={t('ui.copyXml')} />
                </div>
              </details>
            </>
          )
        )}
      </Panel>
    </div>
  )
}
