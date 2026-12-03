export type Party = 'registry' | 'registrar'

export interface Service {
  tlds: string[]
  urls: string[]
}

export interface Bootstrap {
  notModified: boolean
  services: Service[]
  etag: string | null
  lastModified: string | null
  publication: string | null
}

/** 插件存储中的引导文件缓存 */
export interface BootstrapCache {
  services: Service[]
  etag: string | null
  lastModified: string | null
  publication: string | null
  checkedAt: number
}

export interface Registrar {
  name: string | null
  ianaId: string | null
  abuseEmail: string | null
  abusePhone: string | null
}

export interface Contact {
  role: string
  by: Party
  name: string | null
  organization: string | null
  email: string | null
  phone: string | null
  country: string | null
  placeholders: string[]
  remarksRedacted: boolean
}

export interface Redaction {
  field: string
  by: Party
  method: string | null
  reason: string | null
}

export interface DomainInfo {
  ldhName: string
  handle: string | null
  statuses: string[]
  registrar: Registrar | null
  contacts: Contact[]
  events: { registration: string | null; expiration: string | null; lastChanged: string | null; lastRdapUpdate: string | null }
  nameservers: string[]
  dnssec: boolean | null
  redactions: Redaction[]
  sources: { by: Party; url: string; error: string | null }[]
  raw: { by: Party; url: string; json: unknown }[]
}

export interface TldInfo {
  tld: string
  manager: string | null
  registrationUrl: string | null
  nameservers: string[]
  dnssec: boolean | null
  registered: string | null
  lastChanged: string | null
  raw: unknown
}

export type Outcome = { kind: 'found'; info: DomainInfo } | { kind: 'notFound'; server: string } | { kind: 'noRdap'; tld: TldInfo }

export interface Lookup {
  domain: string
  unicode: string | null
  result: Outcome
}

export interface PlanItem {
  input: string
  domain: string | null
  unicode: string | null
  host: string | null
  error: string | null
}

export interface Plan {
  items: PlanItem[]
  duplicates: number
}

/** 按域名缓存的查询结果 */
export type LookupCache = Record<string, { at: number; lookup: Lookup }>
