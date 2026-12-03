import { useState } from 'react'
import { Badge, Button, Checkbox, Empty, Input, Pagination, Panel, Select, Spinner } from '@toolforge/ui'
import { formatBytes, host, usePlugin, useTask } from '@toolforge/plugin-ui-sdk'
import { Download, FolderOpen, Table2 } from 'lucide-react'

interface SchemaNode {
  name: string
  physical: string | null
  logical: string | null
  repetition: string | null
  children: SchemaNode[]
}

interface Group {
  rows: string
  compressed: number
  uncompressed: number
  codecs: string[]
}

interface Inspection {
  version: number
  numRows: string
  createdBy: string | null
  fileSize: number
  footerLength: number
  schema: SchemaNode
  rowGroups: Group[]
  keyValue: { key: string; value: string | null }[]
}

interface Stats {
  min: string | null
  max: string | null
  nullCount: string | null
  distinctCount: string | null
  minExact: boolean
  maxExact: boolean
}

interface GroupDetails {
  columns: {
    path: string[]
    codec: string
    encodings: string[]
    values: string
    compressed: number
    uncompressed: number
    stats: Stats | null
  }[]
}

interface Page {
  columns: string[]
  rows: unknown[][]
}

const PAGE_SIZE = 50

function SchemaTree({ node }: { node: SchemaNode }) {
  const label = (
    <span className="inline-flex flex-wrap items-center gap-2">
      <span className="font-mono font-medium">{node.name}</span>
      {node.physical && <Badge>{node.physical}</Badge>}
      {node.logical && <Badge variant="info">{node.logical}</Badge>}
      {node.repetition && <Badge>{node.repetition}</Badge>}
    </span>
  )
  return node.children.length > 0 ? (
    <details open>
      <summary className="cursor-pointer py-1">{label}</summary>
      <ul className="ml-2 border-l border-border pl-3">
        {node.children.map((child, index) => (
          <li key={index}>
            <SchemaTree node={child} />
          </li>
        ))}
      </ul>
    </details>
  ) : (
    <div className="py-1">{label}</div>
  )
}

function Cell({ value, nullLabel }: { value: unknown; nullLabel: string }) {
  if (value === null) return <span className="text-fg-muted">{nullLabel}</span>
  const text = JSON.stringify(value)
  if (typeof value === 'object' && text.length > 2) {
    return (
      <details>
        <summary className="max-w-60 cursor-pointer truncate">{text}</summary>
        <pre className="max-h-48 max-w-96 overflow-auto whitespace-pre-wrap">{JSON.stringify(value, null, 2)}</pre>
      </details>
    )
  }
  return <span className="whitespace-pre-wrap break-all">{text}</span>
}

export default function ParquetInspector() {
  const { call, t, errorMessage } = usePlugin()
  const preview = useTask<Page>()
  const saving = useTask<{ path: string; rows: number }>()
  const [path, setPath] = useState('')
  const [info, setInfo] = useState<Inspection | null>(null)
  const [group, setGroup] = useState(0)
  const [details, setDetails] = useState<GroupDetails | null>(null)
  const [columns, setColumns] = useState<string[]>([])
  const [page, setPage] = useState(1)
  const [startRow, setStartRow] = useState('1')
  const [rowCount, setRowCount] = useState(String(PAGE_SIZE))
  const [tab, setTab] = useState<'overview' | 'records'>('overview')
  const [pending, setPending] = useState(false)
  const [failure, setFailure] = useState<unknown>(null)
  const [outputFormat, setOutputFormat] = useState<'csv' | 'jsonl'>('jsonl')
  const busy = pending || preview.running || saving.running
  const selectedGroup = info?.rowGroups[group]
  const total = selectedGroup ? Math.min(Number(selectedGroup.rows), Number.MAX_SAFE_INTEGER) : 0
  const error = failure ?? preview.error ?? saving.error

  const resetRows = () => {
    preview.reset()
    saving.reset()
    setPage(1)
    setStartRow('1')
  }

  const pick = async () => {
    setPending(true)
    setFailure(null)
    try {
      const selected = await host.dialog.openFile([{ name: t('ui.fileFilter'), extensions: ['parquet'] }])
      if (!selected) return
      resetRows()
      setDetails(null)
      setInfo(null)
      setPath(selected)
      setGroup(0)
      const next = await call<Inspection>('inspect', { path: selected })
      setInfo(next)
      setColumns(next.schema.children.map((column) => column.name))
      setTab('overview')
      if (next.rowGroups.length) setDetails(await call<GroupDetails>('group', { path: selected, group: 0 }))
    } catch (caught) {
      setFailure(caught)
    } finally {
      setPending(false)
    }
  }

  const switchGroup = async (next: number) => {
    resetRows()
    setGroup(next)
    setPending(true)
    setDetails(null)
    setFailure(null)
    try {
      setDetails(await call<GroupDetails>('group', { path, group: next }))
    } catch (caught) {
      setFailure(caught)
    } finally {
      setPending(false)
    }
  }

  const loadPage = (next: number) => {
    setFailure(null)
    setPage(next)
    setStartRow(String((next - 1) * PAGE_SIZE + 1))
    void preview.start('rows', { path, group, columns, offset: (next - 1) * PAGE_SIZE, limit: PAGE_SIZE })
  }

  const toggleColumn = (name: string, checked: boolean) => {
    resetRows()
    setColumns((previous) => (checked ? [...previous, name] : previous.filter((column) => column !== name)))
  }

  const exportRows = async () => {
    setFailure(null)
    setPending(true)
    try {
      const output = await host.dialog.saveFile(`parquet-rows.${outputFormat}`, [
        { name: outputFormat.toUpperCase(), extensions: [outputFormat] },
      ])
      if (output) {
        await saving.start('export', {
          path,
          group,
          columns,
          offset: Number(startRow) - 1,
          limit: Number(rowCount),
          format: outputFormat,
          output,
        })
      }
    } catch (caught) {
      setFailure(caught)
    } finally {
      setPending(false)
    }
  }

  return (
    <div className="flex h-full min-h-0 flex-col gap-3">
      <Panel title={t('ui.title')} icon={<Table2 />} bodyClassName="space-y-2 p-3">
        <div className="flex flex-wrap items-center gap-2">
          <Button type="button" size="sm" onClick={() => void pick()} disabled={busy}>
            {pending ? <Spinner /> : <FolderOpen />}
            {t('ui.pick')}
          </Button>
          {path && (
            <p className="min-w-0 flex-1 truncate font-mono text-xs text-fg-muted" title={path}>
              {path}
            </p>
          )}
          {info && <Badge>{t('ui.rows', { countText: info.numRows })}</Badge>}
          {info && <Badge>{formatBytes(info.fileSize)}</Badge>}
        </div>
        {error != null && (
          <p role="alert" className="text-sm text-danger">
            {errorMessage(error)}
          </p>
        )}
      </Panel>

      {!info ? (
        <Empty icon={<Table2 />} title={t('ui.empty')} />
      ) : (
        <Panel className="min-h-0 flex-1" bodyClassName="min-h-0 space-y-4 overflow-auto p-3">
          <div className="flex flex-wrap items-center gap-2">
            <Button
              type="button"
              size="sm"
              variant={tab === 'overview' ? 'secondary' : 'ghost'}
              aria-pressed={tab === 'overview'}
              onClick={() => setTab('overview')}
            >
              {t('ui.overview')}
            </Button>
            <Button
              type="button"
              size="sm"
              variant={tab === 'records' ? 'secondary' : 'ghost'}
              aria-pressed={tab === 'records'}
              onClick={() => setTab('records')}
            >
              {t('ui.records')}
            </Button>
            {info.rowGroups.length > 0 && (
              <Select
                size="sm"
                aria-label={t('ui.group')}
                disabled={busy}
                value={group}
                onValueChange={(next) => void switchGroup(next)}
                options={info.rowGroups.map((item, index) => ({
                  value: index,
                  label: t('ui.groupOption', { index: index + 1, rows: item.rows }),
                }))}
              />
            )}
          </div>

          {tab === 'overview' ? (
            <>
              <div className="flex flex-wrap gap-2">
                <Badge>{t('ui.version', { version: info.version })}</Badge>
                <Badge>{t('ui.footer', { size: formatBytes(info.footerLength) })}</Badge>
                {info.createdBy && <Badge>{info.createdBy}</Badge>}
                {selectedGroup?.codecs.map((codec) => (
                  <Badge key={codec}>{codec}</Badge>
                ))}
              </div>
              <section aria-label={t('ui.schema')} className="text-sm">
                <h3 className="font-medium">{t('ui.schema')}</h3>
                <SchemaTree node={info.schema} />
              </section>
              {details && (
                <details open className="space-y-2 text-sm">
                  <summary className="cursor-pointer font-medium">{t('ui.statistics')}</summary>
                  <p className="text-xs text-fg-muted">{t('ui.statsSource')}</p>
                  <div className="overflow-x-auto">
                    <table className="w-full text-left text-xs">
                      <thead className="text-fg-muted">
                        <tr>
                          {['column', 'codec', 'min', 'max', 'nulls'].map((key) => (
                            <th key={key} className="p-2">
                              {t(`ui.${key}`)}
                            </th>
                          ))}
                        </tr>
                      </thead>
                      <tbody>
                        {details.columns.map((column, index) => (
                          <tr key={index} className="border-t border-border font-mono">
                            <td className="p-2">{column.path.join('.')}</td>
                            <td className="p-2">{column.codec}</td>
                            <td className="p-2">
                              {column.stats?.min ?? t('ui.missing')}
                              {column.stats?.min != null && !column.stats.minExact ? t('ui.approximate') : ''}
                            </td>
                            <td className="p-2">
                              {column.stats?.max ?? t('ui.missing')}
                              {column.stats?.max != null && !column.stats.maxExact ? t('ui.approximate') : ''}
                            </td>
                            <td className="p-2">{column.stats?.nullCount ?? t('ui.missing')}</td>
                          </tr>
                        ))}
                      </tbody>
                    </table>
                  </div>
                  {selectedGroup && (
                    <p className="text-xs text-fg-muted">
                      {t('ui.sizes', {
                        compressed: formatBytes(selectedGroup.compressed),
                        uncompressed: formatBytes(selectedGroup.uncompressed),
                      })}
                    </p>
                  )}
                </details>
              )}
              {info.keyValue.length > 0 && (
                <details className="space-y-2 text-sm">
                  <summary className="cursor-pointer font-medium">{t('ui.metadata')}</summary>
                  <dl className="space-y-2">
                    {info.keyValue.map((item, index) => (
                      <div key={index} className="border-b border-border py-1">
                        <dt className="font-mono font-medium">{item.key}</dt>
                        <dd className="whitespace-pre-wrap break-all text-fg-muted">{item.value ?? t('ui.missing')}</dd>
                      </div>
                    ))}
                  </dl>
                </details>
              )}
            </>
          ) : selectedGroup ? (
            <>
              <details className="space-y-2 text-sm">
                <summary className="cursor-pointer font-medium">{t('ui.columns', { count: columns.length })}</summary>
                <div className="flex max-h-36 flex-wrap gap-x-4 gap-y-2 overflow-auto">
                  {info.schema.children.map((column) => (
                    <Checkbox
                      key={column.name}
                      disabled={busy}
                      checked={columns.includes(column.name)}
                      onCheckedChange={(checked) => toggleColumn(column.name, checked)}
                    >
                      {column.name}
                    </Checkbox>
                  ))}
                </div>
              </details>
              <div className="flex flex-wrap items-center gap-2">
                <Button type="button" size="sm" disabled={busy || !columns.length || !total} onClick={() => loadPage(page)}>
                  {t('ui.preview')}
                </Button>
                {(preview.running || saving.running) && (
                  <Button
                    type="button"
                    size="sm"
                    variant="ghost"
                    onClick={() => void (preview.running ? preview.cancel() : saving.cancel())}
                  >
                    {t('ui.cancel')}
                  </Button>
                )}
                {preview.running && <Spinner />}
              </div>
              {total === 0 && <Empty title={t('ui.noRows')} />}
              {preview.result && (
                <div className="overflow-x-auto">
                  <table className="w-full text-left text-xs">
                    <thead>
                      <tr>
                        {preview.result.columns.map((name) => (
                          <th key={name} className="p-2 font-mono">
                            {name}
                          </th>
                        ))}
                      </tr>
                    </thead>
                    <tbody>
                      {preview.result.rows.map((record, index) => (
                        <tr key={index} className="border-t border-border align-top">
                          {record.map((value, col) => (
                            <td key={col} className="max-w-64 p-2 font-mono">
                              <Cell value={value} nullLabel={t('ui.null')} />
                            </td>
                          ))}
                        </tr>
                      ))}
                    </tbody>
                  </table>
                </div>
              )}
              {!busy && columns.length > 0 && (
                <Pagination
                  page={page}
                  pageSize={PAGE_SIZE}
                  total={total}
                  onPageChange={loadPage}
                  prevLabel={t('ui.previous')}
                  nextLabel={t('ui.next')}
                  pageLabel={(number) => t('ui.page', { number })}
                />
              )}
              <details className="space-y-2 text-sm">
                <summary className="cursor-pointer font-medium">{t('ui.export')}</summary>
                <p className="text-xs text-fg-muted">{t('ui.exportNote')}</p>
                <div className="flex flex-wrap items-end gap-2">
                  <label className="grid w-28 gap-1">
                    {t('ui.startRow')}
                    <Input type="number" min={1} value={startRow} onChange={(event) => setStartRow(event.target.value)} />
                  </label>
                  <label className="grid w-28 gap-1">
                    {t('ui.rowCount')}
                    <Input type="number" min={1} max={1000} value={rowCount} onChange={(event) => setRowCount(event.target.value)} />
                  </label>
                  <Select
                    size="sm"
                    aria-label={t('ui.format')}
                    value={outputFormat}
                    onValueChange={setOutputFormat}
                    options={[
                      { value: 'jsonl', label: t('ui.formatJsonl') },
                      { value: 'csv', label: t('ui.formatCsv') },
                    ]}
                  />
                  <Button
                    type="button"
                    size="sm"
                    disabled={
                      busy ||
                      !columns.length ||
                      !total ||
                      !Number.isSafeInteger(Number(startRow)) ||
                      Number(startRow) < 1 ||
                      Number(startRow) > total ||
                      !Number.isInteger(Number(rowCount)) ||
                      Number(rowCount) < 1 ||
                      Number(rowCount) > 1000
                    }
                    onClick={() => void exportRows()}
                  >
                    <Download />
                    {t('ui.save')}
                  </Button>
                </div>
                {saving.result && (
                  <p role="status" className="text-xs text-fg-muted">
                    {t('ui.saved', { count: saving.result.rows, path: saving.result.path })}
                  </p>
                )}
              </details>
            </>
          ) : (
            <Empty title={t('ui.noRows')} />
          )}
        </Panel>
      )}
    </div>
  )
}
