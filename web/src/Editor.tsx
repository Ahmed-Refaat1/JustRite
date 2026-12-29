import { useEffect, useState, useRef } from 'react'
import { Util } from 'pdfjs-dist'
import {
  MousePointer2,
  PenLine,
  FileText,
  Type,
  Highlighter,
  ImagePlus,
  Signature as Pen,
  Square,
  Circle,
  Minus,
  EyeOff,
  Eraser,
  Redo2,
  Undo2,
  ChevronLeft,
  ChevronRight,
  PanelLeft,
  Save,
  Download,
  Search,
  ZoomIn,
  ZoomOut,
  LayoutGrid,
  Printer,
  Grid2x2,
  Replace,
  Trash2,
  Check,
} from 'lucide-react'
import { EditorBar, Modal, Spinner } from './ui'
import { Organize, Signature, Thumb, SearchPdf } from './EditorPanels'
import {
  type Entry,
  pick,
  request,
  processFiles,
  download,
  desktop,
  errorText,
  go,
  report,
  save,
  notify,
} from './api'
import { loadPdf, raster, type PdfDoc } from './render'
import {
  type Mark,
  type PageItem,
  type Point,
  hit,
  loadImage,
  overlay,
  produce,
} from './marks'
import { findTool } from './catalog'
import './editor.css'

type Loaded = { doc: PdfDoc; file: File; rev: number }
const tools = [
  ['select', 'Select and move', MousePointer2],
  ['text', 'Add text', Type],
  ['replace', 'Replace text', Replace],
  ['form', 'Fill form', FileText],
  ['pen', 'Draw', PenLine],
  ['highlight', 'Highlight', Highlighter],
  ['line', 'Line', Minus],
  ['rect', 'Rectangle', Square],
  ['ellipse', 'Ellipse', Circle],
  ['image', 'Add image', ImagePlus],
  ['sign', 'Sign PDF', Pen],
  ['redact', 'Redact', EyeOff],
  ['erase', 'Erase added marks', Eraser],
] as const
const jumpMode = (mode: string) =>
  ['highlight', 'form', 'redact'].includes(mode) ? mode : 'select'
type TextBox = Point & { w: number; h: number; value: string; box?: boolean }
type EditState = { mark: Mark; existing?: Mark }
type Gesture = { origin: Point; mark: Mark; previous?: Mark; resize?: boolean }
function PdfEditor({
  file,
  data,
  action,
  replace,
  tool,
}: {
  file: Entry
  data: Loaded
  action: string
  replace: (f: Loaded) => void
  tool: (op: string, entry: Entry) => void
}) {
  const { doc } = data
  const [n, jump] = useState(1),
    [side, toggle] = useState(innerWidth > 760)
  const [zoom, scale] = useState(1),
    [mode, choose] = useState(jumpMode(action))
  const [color, ink] = useState('#2158e5'),
    [stroke, width] = useState(4)
  const [panel, set] = useState(
    ['organize', 'sign', 'image'].includes(action) ? action : '',
  )
  const [busy, loading] = useState(''),
    [rendered, ready] = useState<HTMLCanvasElement>()
  const [marks, change] = useState<Mark[]>([]),
    [selection, select] = useState<Mark>(),
    [draft, preview] = useState<Mark>(),
    [editing, edit] = useState<EditState>()
  const [boxes, boxesSet] = useState<TextBox[]>([]),
    [back, before] = useState<Mark[][]>([]),
    [ahead, after] = useState<Mark[][]>([])
  const [failure, fail] = useState('')
  const gesture = useRef<Gesture | null>(null),
    layer = useRef<HTMLCanvasElement>(null),
    base = useRef<HTMLDivElement>(null),
    surface = useRef<HTMLDivElement>(null)
  const permanent = marks.some((m) => m.kind === 'redact' || m.mask)
  const height = rendered ? (rendered.height / rendered.width) * 1000 : 1294
  const close = () => {
    set('')
    edit(undefined)
  }
  useEffect(() => {
    const mobile = matchMedia('(max-width:760px)')
    const apply = () => toggle(!mobile.matches)
    mobile.addEventListener('change', apply)
    return () => mobile.removeEventListener('change', apply)
  }, [])
  function record(next: Mark[], chosen?: Mark) {
    before([...back.slice(-79), marks])
    after([])
    change(next)
    select(chosen)
  }
  function undo() {
    if (back.length) {
      change(back.at(-1)!)
      before(back.slice(0, -1))
      after([...ahead, marks])
      select(undefined)
    }
  }
  function redo() {
    if (ahead.length) {
      change(ahead.at(-1)!)
      after(ahead.slice(0, -1))
      before([...back, marks])
      select(undefined)
    }
  }
  function removeSelected() {
    if (selection) record(marks.filter((m) => m !== selection))
  }
  function pickMode(v: string) {
    select(undefined)
    if (v === 'sign' || v === 'image') {
      set(v)
      return
    }
    choose(v)
  }
  async function output() {
    return produce(doc, data.file, marks)
  }
  async function saveEdits(order?: PageItem[], leave = false) {
    close()
    loading('Saving PDF…')
    try {
      let f = await output()
      if (order)
        f = await processFiles([f], [{ op: 'organize', options: { order } }])
      const loaded = await loadPdf(new Uint8Array(await f.arrayBuffer()))
        .promise
      const next = await save(file.id, data.rev, f)
      const updated = new File([f], file.name, { type: 'application/pdf' })
      replace({ doc: loaded, file: updated, rev: next.rev })
      notify('Saved to My files')
      if (leave) go('home')
    } catch (e) {
      fail(errorText(e))
    } finally {
      loading('')
    }
  }
  async function exportFile(print = false) {
    loading('Preparing document…')
    try {
      const f = await output()
      if (!print) download(f, file.name)
      else {
        const frame = document.createElement('iframe')
        frame.style.cssText =
          'position:fixed;width:1px;height:1px;bottom:0;opacity:0'
        frame.src = URL.createObjectURL(f)
        frame.onload = () => frame.contentWindow?.print()
        document.body.appendChild(frame)
        setTimeout(() => {
          URL.revokeObjectURL(frame.src)
          frame.remove()
        }, 120000)
      }
    } catch (e) {
      fail(errorText(e))
    } finally {
      loading('')
    }
  }
  useEffect(() => {
    function navigate(event: Event) {
      if (
        marks.length &&
        panel !== 'leave' &&
        !window.confirm('Leave the PDF and discard unsaved edits?')
      )
        event.preventDefault()
    }
    window.addEventListener('jr-navigate', navigate)
    function guard(event: BeforeUnloadEvent) {
      if (marks.length) {
        event.preventDefault()
        event.returnValue = true
      }
    }
    function key(e: KeyboardEvent) {
      if (
        panel ||
        editing ||
        busy ||
        (e.target as HTMLElement).matches('input, textarea,select')
      )
        return
      if (e.ctrlKey || e.metaKey) {
        if (e.key.toLowerCase() === 'z') {
          e.preventDefault()
          if (e.shiftKey) redo()
          else undo()
        }
        if (e.key.toLowerCase() === 's') {
          e.preventDefault()
          if (marks.length) void saveEdits()
        }
        if (e.key.toLowerCase() === 'f') {
          e.preventDefault()
          set('search')
        }
      } else {
        if (e.key === 'Delete' || e.key === 'Backspace') removeSelected()
        if (e.key === 'Escape') pickMode('select')
        if (e.key === 'ArrowRight' && n < doc.numPages) jump(n + 1)
        if (e.key === 'ArrowLeft' && n > 1) jump(n - 1)
      }
    }
    window.addEventListener('keydown', key)
    window.addEventListener('beforeunload', guard)
    return () => {
      window.removeEventListener('jr-navigate', navigate)
      window.removeEventListener('keydown', key)
      window.removeEventListener('beforeunload', guard)
    }
  })
  useEffect(() => {
    let active = true
    ready(undefined)
    select(undefined)
    preview(undefined)
    boxesSet([])
    gesture.current = null
    doc
      .getPage(n)
      .then((p) => raster(p, Math.min(3200, Math.max(1450, 1300 * zoom))))
      .then((canvas) => {
        if (!active) return
        ready(canvas)
        base.current?.replaceChildren(canvas)
      })
      .catch((e) => {
        if (active) fail(errorText(e))
      })
    return () => {
      active = false
    }
  }, [n, doc, zoom])
  useEffect(() => {
    surface.current?.scrollTo(0, 0)
    document
      .getElementById('jr-thumb-' + n)
      ?.scrollIntoView({ block: 'nearest' })
  }, [n])
  useEffect(() => {
    let active = true
    if (!['replace', 'form'].includes(mode)) return
    async function scan() {
      const page = await doc.getPage(n)
      const vp = page.getViewport({
        scale: 1000 / page.getViewport({ scale: 1 }).width,
      })
      const found: TextBox[] = []
      if (mode === 'replace') {
        const contents = await page.getTextContent()
        for (const item of contents.items) {
          if (!('str' in item) || !item.str.trim()) continue
          const t = Util.transform(vp.transform, item.transform)
          const h = Math.hypot(t[2], t[3])
          if (Math.abs(t[1]) > 0.2) continue
          found.push({
            value: item.str,
            x: t[4],
            y: t[5] - 0.87 * h,
            h: h * 1.13,
            w: item.width * vp.scale,
          })
        }
      } else {
        const annotations = await page.getAnnotations()
        for (const a of annotations) {
          if (a.subtype !== 'Widget' || !a.rect) continue
          const [x, y, b, r] = vp.convertToViewportRectangle(a.rect)
          found.push({
            x: Math.min(x, b),
            y: Math.min(y, r),
            w: Math.abs(x - b),
            h: Math.abs(y - r),
            value: a.fieldType === 'Btn' ? '✓' : '',
            box: a.fieldType === 'Btn',
          })
        }
      }
      if (active) boxesSet(found)
    }
    scan().catch(report)
    return () => {
      active = false
    }
  }, [mode, n, doc])
  useEffect(() => {
    const c = layer.current
    if (!c || !rendered) return
    c.width = rendered.width
    c.height = rendered.height
    const items = marks.filter(
      (m) => m.page === n && m !== gesture.current?.previous,
    )
    if (draft) items.push(draft)
    overlay(c, items)
  }, [marks, draft, rendered, n])
  function point(e: React.PointerEvent) {
    const rect = layer.current!.getBoundingClientRect()
    return {
      x: ((e.clientX - rect.left) * 1000) / rect.width,
      y: ((e.clientY - rect.top) * 1000) / rect.width,
    }
  }
  function beginText(p: Point, box?: TextBox) {
    const size = box ? Math.min(box.h * 0.87, 150) : mode === 'form' ? 21 : 28
    const m: Mark = {
      kind: 'text',
      ...p,
      page: n,
      text: box?.value || '',
      color: '#111827',
      size,
      w: box?.w || 100,
      h: box?.h || size,
    }
    if (mode === 'replace' && box)
      m.mask = { x: p.x - 1, y: p.y - 1, w: box.w + 2, h: box.h + 2 }
    if (box?.box) {
      record([...marks, m], m)
      return
    }
    edit({ mark: m })
  }
  function applyText() {
    const { mark, existing } = editing!
    const ctx = document.createElement('canvas').getContext('2d')!
    ctx.font = mark.size + 'px Arial'
    const lines = (mark.text || '').split('\n')
    const value = {
      ...mark,
      w: Math.max(...lines.map((t) => ctx.measureText(t).width), 20),
      h: lines.length * mark.size * 1.22,
    }
    record(
      existing
        ? marks.map((m) => (m === existing ? value : m))
        : [...marks, value],
      value,
    )
    edit(undefined)
    if (mode !== 'form') choose('select')
  }
  function addImage(image: HTMLImageElement) {
    const w = Math.min(360, (440 * image.width) / image.height),
      h = (w * image.height) / image.width
    const m = {
      kind: 'image',
      image,
      w,
      h,
      x: 500 - w / 2,
      y: (height - h) / 2,
      color,
      size: 1,
      page: n,
    }
    record([...marks, m], m)
    choose('select')
    close()
  }
  function down(e: React.PointerEvent<HTMLCanvasElement>) {
    if (e.button !== 0) return
    const p = point(e)
    if (mode === 'text' || mode === 'form') {
      beginText(p)
      return
    }
    if (mode === 'replace') {
      notify('Select a highlighted line of text to replace it.')
      return
    }
    const found = marks.findLast((m) => m.page === n && hit(m, p))
    if (mode === 'erase') {
      if (found) record(marks.filter((m) => m !== found))
      return
    }
    let mark: Mark = {
      kind: mode,
      ...p,
      w: 0,
      h: 0,
      color: mode === 'highlight' ? '#ffcc00' : color,
      size: stroke,
      page: n,
    }
    const resize =
      !!selection &&
      !!selection.image &&
      Math.hypot(
        selection.x + selection.w - p.x,
        selection.y + selection.h - p.y,
      ) < 24
    const previous =
      mode === 'select' ? (resize ? selection : found) : undefined
    if (mode === 'select' && !previous) {
      select(undefined)
      return
    }
    if (previous) mark = previous
    if (mode === 'pen') mark.points = [p]
    select(previous)
    gesture.current = { mark, origin: p, previous, resize }
    preview(mark)
    e.currentTarget.setPointerCapture(e.pointerId)
  }
  function move(e: React.PointerEvent<HTMLCanvasElement>) {
    if (!gesture.current) return
    const p = point(e),
      { origin, mark, previous, resize } = gesture.current
    const dx = p.x - origin.x,
      dy = p.y - origin.y
    if (previous) {
      if (resize) {
        const w = Math.max(35, previous.w + dx)
        preview({ ...previous, w, h: (previous.h * w) / previous.w })
        return
      }
      preview({
        ...previous,
        x: previous.x + dx,
        y: previous.y + dy,
        points: previous.points?.map((q) => ({ x: q.x + dx, y: q.y + dy })),
      })
    } else if (mark.points) {
      mark.points.push(p)
      preview({ ...mark })
    } else preview({ ...mark, w: dx, h: dy })
  }
  function up() {
    if (!gesture.current) return
    const { previous } = gesture.current
    gesture.current = null
    if (
      draft &&
      draft !== previous &&
      (draft.points || Math.abs(draft.w) + Math.abs(draft.h) > 4)
    ) {
      record(
        previous
          ? marks.map((m) => (m === previous ? draft : m))
          : [...marks, draft],
        previous ? draft : undefined,
      )
    }
    preview(undefined)
  }
  function pos(m: { x: number; y: number; w: number; h: number }) {
    return {
      left: Math.min(m.x, m.x + m.w) / 10 + '%',
      top: (Math.min(m.y, m.y + m.h) / height) * 100 + '%',
      width: Math.abs(m.w) / 10 + '%',
      height: (Math.abs(m.h) / height) * 100 + '%',
    }
  }
  const selected = draft || selection
  const hint = permanent
    ? 'Saving will flatten all pages into images. Download a copy to keep the original.'
    : mode === 'replace'
      ? 'Choose a text line. Replacement flattens the document.'
      : mode === 'redact'
        ? 'Draw a box over sensitive content. Export creates a flat, image-only PDF.'
        : mode === 'form'
          ? 'Click a field or anywhere on the page to enter text.'
          : selection?.image
            ? 'Drag the image to move it. Drag the corner to resize.'
            : ''
  return (
    <div className="pdf-page">
      <EditorBar
        file={file}
        status={marks.length ? 'Unsaved edits' : 'Saved'}
        back={() => (marks.length ? set('leave') : go('home'))}
      >
        <button
          className="icon-btn"
          title="Find text"
          onClick={() => set('search')}
        >
          <Search />
        </button>
        <button
          className="icon-btn print"
          title="Print"
          onClick={() => exportFile(true)}
        >
          <Printer />
        </button>
        <button
          className="icon-btn"
          title="Organize pages"
          onClick={() => set('organize')}
        >
          <LayoutGrid />
        </button>
        <button
          className="icon-btn"
          title="PDF tools"
          onClick={() => set('tools')}
        >
          <Grid2x2 />
        </button>
        <button
          className="btn"
          title="Save edits"
          disabled={!marks.length}
          onClick={() => saveEdits()}
        >
          <Save />
          <span>Save</span>
        </button>
        <button
          className="btn primary"
          title={desktop ? 'Save PDF as…' : 'Download PDF'}
          onClick={() => exportFile()}
        >
          <Download />
          <span>{desktop ? 'Save as…' : 'Download'}</span>
        </button>
      </EditorBar>
      <div className="pdf-toolrow row">
        <button
          className={'icon-btn ' + (side ? 'active' : '')}
          title="Pages"
          onClick={() => toggle(!side)}
        >
          <PanelLeft />
        </button>
        <span className="rule" />
        {tools.map(([key, title, Icon]) => (
          <button
            key={key}
            className={'icon-btn ' + (mode === key ? 'active' : '')}
            title={title}
            aria-label={title}
            onClick={() => pickMode(key)}
          >
            <Icon />
          </button>
        ))}
        <span className="rule" />
        <input
          type="color"
          aria-label="Drawing color"
          value={color}
          onChange={(e) => ink(e.target.value)}
        />
        <select
          title="Stroke width"
          value={stroke}
          onChange={(e) => width(+e.target.value)}
        >
          {[1, 2, 4, 6, 10, 16].map((w) => (
            <option key={w} value={w}>
              {w} px
            </option>
          ))}
        </select>
        <span className="rule" />
        <button
          className="icon-btn"
          title="Undo"
          disabled={!back.length}
          onClick={undo}
        >
          <Undo2 />
        </button>
        <button
          className="icon-btn"
          title="Redo"
          disabled={!ahead.length}
          onClick={redo}
        >
          <Redo2 />
        </button>
        {selection && (
          <button
            className="icon-btn danger"
            title="Delete selection"
            onClick={removeSelected}
          >
            <Trash2 />
          </button>
        )}
      </div>
      {hint && <div className="hint">{hint}</div>}
      <div className="pdf-body">
        {side && (
          <aside className="pdf-side">
            {Array.from({ length: doc.numPages }, (_, i) => (
              <button
                id={'jr-thumb-' + (i + 1)}
                key={i}
                className={n === i + 1 ? 'current' : ''}
                onClick={() => {
                  jump(i + 1)
                  if (innerWidth < 760) toggle(false)
                }}
              >
                <Thumb doc={doc} n={i + 1} />
                <span>
                  {i + 1}
                  {marks.some((m) => m.page === i + 1) ? ' •' : ''}
                </span>
              </button>
            ))}
          </aside>
        )}
        <div className="surface" ref={surface}>
          {!rendered && <Spinner label="Rendering page…" />}
          <div
            className={'pdf-paper ' + mode}
            style={{
              width: 'min(' + zoom * 830 + 'px, ' + zoom * 100 + '%)',
              display: rendered ? 'block' : 'none',
            }}
          >
            <div ref={base} />
            <canvas
              className="annotation"
              ref={layer}
              onPointerDown={down}
              onPointerMove={move}
              onPointerUp={up}
              onPointerCancel={up}
              onDoubleClick={() => {
                if (selection?.text !== undefined)
                  edit({ mark: selection, existing: selection })
              }}
            />
            {selected && !selected.points && mode === 'select' && (
              <div className="selection" style={pos(selected)}>
                {selected.image && <i />}
              </div>
            )}
            {(mode === 'replace' || mode === 'form') &&
              boxes.map((box, i) => (
                <button
                  key={i}
                  title={box.value || 'Fill field'}
                  className="line-box"
                  style={pos(box)}
                  onClick={() => beginText({ x: box.x, y: box.y }, box)}
                />
              ))}
          </div>
        </div>
      </div>
      <div className="pdf-foot row center">
        <button
          className="icon-btn"
          title="Previous page"
          disabled={n === 1}
          onClick={() => jump(n - 1)}
        >
          <ChevronLeft />
        </button>
        <span>
          {n} / {doc.numPages}
        </span>
        <button
          className="icon-btn"
          title="Next page"
          disabled={n === doc.numPages}
          onClick={() => jump(n + 1)}
        >
          <ChevronRight />
        </button>
        <span className="rule" />
        <button
          className="icon-btn"
          title="Zoom out"
          disabled={zoom <= 0.5}
          onClick={() => scale(zoom - 0.25)}
        >
          <ZoomOut />
        </button>
        <button title="Reset zoom" onClick={() => scale(1)}>
          {Math.round(zoom * 100)}%
        </button>
        <button
          className="icon-btn"
          title="Zoom in"
          disabled={zoom >= 3}
          onClick={() => scale(zoom + 0.25)}
        >
          <ZoomIn />
        </button>
      </div>
      {panel === 'leave' && (
        <Modal title="Save your edits?" close={close}>
          <p>Your PDF has unsaved changes.</p>
          <div className="row end wrap">
            <button className="btn" onClick={close}>
              Keep editing
            </button>
            <button className="btn danger" onClick={() => go('home')}>
              Discard
            </button>
            <button
              className="btn primary"
              onClick={() => saveEdits(undefined, true)}
            >
              Save & close
            </button>
          </div>
        </Modal>
      )}
      {panel === 'organize' && (
        <Organize doc={doc} apply={saveEdits} close={close} />
      )}
      {panel === 'search' && <SearchPdf doc={doc} jump={jump} close={close} />}
      {panel === 'sign' && <Signature add={addImage} close={close} />}
      {panel === 'image' && (
        <Modal title="Add image" close={close}>
          <button
            className="drop"
            style={{ width: '100%' }}
            onClick={async () => {
              const [f] = await pick('image/png,image/jpeg,image/webp')
              if (f) {
                const url = URL.createObjectURL(f)
                try {
                  addImage(await loadImage(url))
                } finally {
                  URL.revokeObjectURL(url)
                }
              }
            }}
          >
            <ImagePlus />
            Choose image
          </button>
        </Modal>
      )}
      {panel === 'tools' && (
        <Modal title="PDF tools" close={close}>
          {marks.length ? (
            <p>Save your edits before using a tool.</p>
          ) : (
            <div className="formats">
              {[
                'merge',
                'split',
                'compress',
                'rotate',
                'watermark',
                'numbers',
                'protect',
                'ocr',
                'text',
                'docx',
                'jpg',
                'workflow',
              ].map((op) => {
                const t = findTool(op)
                return (
                  <button
                    className="menu-item"
                    key={op}
                    onClick={() => {
                      close()
                      tool(op, file)
                    }}
                  >
                    <t.icon />
                    {t.title}
                  </button>
                )
              })}
            </div>
          )}
        </Modal>
      )}
      {editing && (
        <Modal
          title={editing.mark.mask ? 'Replace text' : 'Edit text'}
          close={close}
        >
          <div className="form">
            <textarea
              className="field"
              rows={3}
              autoFocus
              value={editing.mark.text}
              onChange={(e) =>
                edit({
                  ...editing,
                  mark: { ...editing.mark, text: e.target.value },
                })
              }
              onKeyDown={(e) => {
                if (e.key === 'Enter' && !e.shiftKey) {
                  e.preventDefault()
                  applyText()
                }
              }}
            />
            <div className="row">
              <input
                type="color"
                aria-label="Text color"
                value={editing.mark.color}
                onChange={(e) =>
                  edit({
                    ...editing,
                    mark: { ...editing.mark, color: e.target.value },
                  })
                }
              />
              <label>
                Size{' '}
                <input
                  style={{ width: 90 }}
                  className="field"
                  type="number"
                  min={6}
                  max={200}
                  value={Math.round(editing.mark.size)}
                  onChange={(e) =>
                    edit({
                      ...editing,
                      mark: { ...editing.mark, size: +e.target.value },
                    })
                  }
                />
              </label>
              <span className="spacer" />
              <button className="btn primary" onClick={applyText}>
                <Check />
                Apply
              </button>
            </div>
          </div>
        </Modal>
      )}
      {busy && (
        <div className="importing">
          <Spinner label={busy} />
        </div>
      )}
      {failure && (
        <Modal title="Could not finish" close={() => fail('')}>
          <p className="error">{failure}</p>
        </Modal>
      )}
    </div>
  )
}
export default function Editor({
  file,
  action,
  tool,
}: {
  file: Entry
  action?: string
  tool: (op: string, f: Entry) => void
}) {
  const [loaded, set] = useState<Loaded>(),
    [error, fail] = useState(''),
    [password, type] = useState(''),
    [locked, lock] = useState(false)
  async function read(unlock = false) {
    fail('')
    try {
      const r = await request('files/' + file.id)
      let source = new File([await r.blob()], file.name, {
        type: 'application/pdf',
      })
      if (unlock)
        source = await processFiles(
          [source],
          [{ op: 'unlock', options: { password } }],
        )
      const doc = await loadPdf(new Uint8Array(await source.arrayBuffer()))
        .promise
      set({ doc, file: source, rev: Number(r.headers.get('x-revision')) })
    } catch (e) {
      if ((e as Error).name === 'PasswordException') lock(true)
      else fail(errorText(e))
    }
  }
  useEffect(() => {
    void read()
  }, [file.id])
  useEffect(
    () => () => {
      void loaded?.doc.destroy()
    },
    [loaded],
  )
  return loaded ? (
    <PdfEditor
      key={loaded.rev}
      data={loaded}
      file={file}
      action={loaded.rev === file.rev ? action || '' : ''}
      replace={set}
      tool={tool}
    />
  ) : locked || error ? (
    <Modal
      title={locked ? 'Password required' : 'Unable to open PDF'}
      close={() => go('home')}
    >
      {locked && (
        <form
          className="form"
          onSubmit={(e) => {
            e.preventDefault()
            void read(true)
          }}
        >
          <p>
            Saving edits will replace the protected document with an unlocked
            copy.
          </p>
          <input
            className="field"
            type="password"
            autoFocus
            value={password}
            onChange={(e) => type(e.target.value)}
          />
          <button className="btn primary">Unlock</button>
        </form>
      )}
      {error && <p className="error">{error}</p>}
    </Modal>
  ) : (
    <Spinner label="Opening PDF…" />
  )
}
