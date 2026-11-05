import { useState } from 'react'
import { Button, Empty, Panel, Spinner, cn } from '@toolforge/ui'
import { host, useDebouncedCall, usePlugin } from '@toolforge/plugin-ui-sdk'
import { FileDiff, FilePlus, FileUp } from 'lucide-react'

interface Segment {
  text: string
  emphasized: boolean
}
interface Line {
  number: number
  segments: Segment[]
}
interface Row {
  tag: 'equal' | 'delete' | 'insert' | 'change'
  left: Line | null
  right: Line | null
}
interface DiffOut {
  mode: string
  identical: boolean
  rows: Row[]
  truncated: boolean
  stats: { added: number; removed: number; changed: number; unchanged: number; ignored: number; similarity: number }
  unified: string
}

const LEFT_SAMPLE = `ToolForge 0.2.4
工具列表已更新
新增车辆解析插件
支持离线转换`

const RIGHT_SAMPLE = `ToolForge 0.2.5
工具列表已更新
新增证件照制作插件
支持离线转换`

const TAG_STYLE: Record<Row['tag'], string> = {
  equal: 'bg-transparent',
  delete: 'bg-danger-soft/50',
  insert: 'bg-success-soft/50',
  change: 'bg-warning-soft/50',
}

export default function TextDiff() {
  const { t, errorMessage } = usePlugin()
  const [left, setLeft] = useState(LEFT_SAMPLE) // tf-allow: 默认值
  const [right, setRight] = useState(RIGHT_SAMPLE) // tf-allow: 默认值
  const [leftPath, setLeftPath] = useState('') // tf-allow: 默认值
  const [rightPath, setRightPath] = useState('') // tf-allow: 默认值
  const diffed = useDebouncedCall<DiffOut>(
    left || right ? 'diff' : null,
    { left, right },
    [left, right],
  )

  const pick = async (side: 'left' | 'right') => {
    const path = await host.dialog.openFile([{ name: t('fileFilter'), extensions: ['txt', 'md', 'json', 'csv', 'log', 'rs', 'ts', 'js', 'toml', 'yaml', 'yml'] }])
    if (!path) return
    try {
      const text = await host.fs.readText(path)
      if (side === 'left') {
        setLeft(text)
        setLeftPath(path)
      } else {
        setRight(text)
        setRightPath(path)
      }
    } catch {
      if (side === 'left') setLeftPath(t('loadFailed'))
      else setRightPath(t('loadFailed'))
    }
  }

  return (
    <div className="flex h-full min-h-0 flex-col gap-3">
      <div className="grid min-h-0 flex-1 grid-cols-2 gap-3">
        <Panel
          icon={<FileDiff />}
          title={leftPath || t('left')}
          bodyClassName="p-0"
          actions={
            <Button size="sm" onClick={() => pick('left')}>
              <FileUp />
              {t('openFile')}
            </Button>
          }
        >
          <textarea
            value={left}
            onChange={(event) => setLeft(event.target.value)}
            spellCheck={false}
            aria-label={t('left')}
            className="h-full min-h-0 w-full resize-none bg-transparent p-2 font-mono text-[12.5px] text-fg outline-none"
          />
        </Panel>
        <Panel
          icon={<FileDiff />}
          title={rightPath || t('right')}
          bodyClassName="p-0"
          actions={
            <Button size="sm" onClick={() => pick('right')}>
              <FileUp />
              {t('openFile')}
            </Button>
          }
        >
          <textarea
            value={right}
            onChange={(event) => setRight(event.target.value)}
            spellCheck={false}
            aria-label={t('right')}
            className="h-full min-h-0 w-full resize-none bg-transparent p-2 font-mono text-[12.5px] text-fg outline-none"
          />
        </Panel>
      </div>
      <Panel
        icon={<FileDiff />}
        title={diffed.result ? `${t('result')} · +${diffed.result.stats.added} −${diffed.result.stats.removed} ~${diffed.result.stats.changed} =${diffed.result.stats.unchanged} · ${(diffed.result.stats.similarity * 100).toFixed(1)}%` : t('result')}
        className="min-h-0 flex-1"
        bodyClassName="min-h-0 overflow-auto p-0"
        extra={diffed.pending && <Spinner className="size-3.5" />}
      >
        {diffed.error ? (
          <p className="p-3 text-xs text-danger">{errorMessage(diffed.error)}</p>
        ) : diffed.result ? (
          diffed.result.identical ? (
            <Empty icon={<FilePlus />} title={t('identical')} />
          ) : (
            <table className="w-full table-fixed border-collapse font-mono text-[11.5px]">
              <tbody>
                {diffed.result.rows.map((row, index) => (
                  <tr key={index}>
                    <td className="w-10 select-none border-r border-border px-1 text-right align-top text-fg-subtle">
                      {row.left?.number ?? ''}
                    </td>
                    <td className={cn('w-1/2 break-all border-r border-border px-1.5 align-top', TAG_STYLE[row.tag])}>
                      {row.left?.segments.map((segment, segmentIndex) => (
                        <span key={segmentIndex} className={segment.emphasized ? 'font-semibold text-danger' : undefined}>
                          {segment.text}
                        </span>
                      ))}
                    </td>
                    <td className="w-10 select-none border-r border-border px-1 text-right align-top text-fg-subtle">
                      {row.right?.number ?? ''}
                    </td>
                    <td className={cn('w-1/2 break-all px-1.5 align-top', TAG_STYLE[row.tag])}>
                      {row.right?.segments.map((segment, segmentIndex) => (
                        <span key={segmentIndex} className={segment.emphasized ? 'font-semibold text-success' : undefined}>
                          {segment.text}
                        </span>
                      ))}
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          )
        ) : (
          <Empty icon={<FileDiff />} title={t('result')} />
        )}
      </Panel>
    </div>
  )
}
