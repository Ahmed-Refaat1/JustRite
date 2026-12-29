import { useRef, useState, useEffect } from 'react'
import {
  ArrowLeft,
  ArrowRight,
  Check,
  Copy,
  RotateCw,
  Trash2,
} from 'lucide-react'
import { Modal } from './ui'
import { raster, type PdfDoc } from './render'
import { loadImage, type PageItem, type Point } from './marks'
import { report } from './api'

export function Thumb({
  doc,
  n,
  rotation = 0,
}: {
  doc: PdfDoc
  n: number
  rotation?: number
}) {
  const box = useRef<HTMLDivElement>(null)
  useEffect(() => {
    let active = true
    const track = new IntersectionObserver(
      ([v]) => {
        if (!v.isIntersecting) return
        track.disconnect()
        doc
          .getPage(n)
          .then((p) => raster(p, 235, rotation))
          .then((c) => {
            if (active) box.current?.replaceChildren(c)
          })
          .catch(() => {})
      },
      { rootMargin: '200px' },
    )
    track.observe(box.current!)
    return () => {
      active = false
      track.disconnect()
    }
  }, [doc, n, rotation])
  return <div className="pdf-thumb" ref={box} />
}
export function Organize({
  doc,
  apply,
  close,
}: {
  doc: PdfDoc
  apply: (order: PageItem[]) => void
  close: () => void
}) {
  const [order, set] = useState(() =>
    Array.from({ length: doc.numPages }, (_, i) => ({
      page: i + 1,
      rotate: 0,
    })),
  )
  const drag = useRef(-1)
  function move(i: number, j: number) {
    if (i === j || i < 0 || j < 0 || j >= order.length) return
    const list = order.slice()
    list.splice(j, 0, ...list.splice(i, 1))
    set(list)
  }
  return (
    <Modal wide title="Organize pages" close={close}>
      <p>
        Drag pages to reorder them. Applying the layout also saves your current
        edits.
      </p>
      <div className="organize">
        {order.map((item, i) => (
          <div
            key={i}
            className="page-tile"
            draggable
            onDragStart={() => (drag.current = i)}
            onDragOver={(e) => e.preventDefault()}
            onDrop={() => move(drag.current, i)}
          >
            <Thumb doc={doc} n={item.page} rotation={item.rotate} />
            <small>Page {item.page}</small>
            <div className="row center">
              <button
                title="Move left"
                disabled={i === 0}
                onClick={() => move(i, i - 1)}
              >
                <ArrowLeft />
              </button>
              <button
                title="Rotate clockwise"
                onClick={() =>
                  set(
                    order.map((o, j) =>
                      i === j ? { ...o, rotate: (o.rotate + 90) % 360 } : o,
                    ),
                  )
                }
              >
                <RotateCw />
              </button>
              <button
                title="Duplicate page"
                onClick={() =>
                  set([...order.slice(0, i), item, ...order.slice(i)])
                }
              >
                <Copy />
              </button>
              <button
                title="Remove page"
                disabled={order.length === 1}
                onClick={() => set(order.filter((_, j) => j !== i))}
              >
                <Trash2 />
              </button>
              <button
                title="Move right"
                disabled={i === order.length - 1}
                onClick={() => move(i, i + 1)}
              >
                <ArrowRight />
              </button>
            </div>
          </div>
        ))}
      </div>
      <div className="row end">
        <button className="btn" onClick={close}>
          Cancel
        </button>
        <button className="btn primary" onClick={() => apply(order)}>
          <Check />
          Apply & save
        </button>
      </div>
    </Modal>
  )
}
export function Signature({
  close,
  add,
}: {
  close: () => void
  add: (img: HTMLImageElement) => void
}) {
  const pad = useRef<HTMLCanvasElement>(null)
  const [typed, type] = useState(''),
    [mode, choose] = useState('Draw'),
    [ink, color] = useState('#12265e'),
    [dirty, drawn] = useState(false)
  const last = useRef<Point | null>(null)
  function clear() {
    pad.current!.getContext('2d')!.clearRect(0, 0, 900, 320)
    drawn(false)
  }
  function stroke(e: React.PointerEvent<HTMLCanvasElement>, start = false) {
    const el = pad.current!,
      bounds = el.getBoundingClientRect()
    if (start) el.setPointerCapture(e.pointerId)
    else if (!last.current) return
    const ctx = el.getContext('2d')!
    const p = {
      x: ((e.clientX - bounds.left) * el.width) / bounds.width,
      y: ((e.clientY - bounds.top) * el.height) / bounds.height,
    }
    ctx.lineWidth = 5
    ctx.lineCap = 'round'
    ctx.strokeStyle = ink
    ctx.beginPath()
    ctx.moveTo(last.current?.x ?? p.x, last.current?.y ?? p.y)
    ctx.lineTo(p.x, p.y)
    ctx.stroke()
    last.current = p
    drawn(true)
  }
  function apply() {
    const c = pad.current!
    if (mode === 'Type') {
      clear()
      const ctx = c.getContext('2d')!
      ctx.fillStyle = ink
      ctx.font = '600 135px Caveat'
      ctx.textBaseline = 'middle'
      ctx.textAlign = 'center'
      ctx.fillText(typed, 450, 160, 855)
    }
    loadImage(c.toDataURL()).then(add).catch(report)
  }
  return (
    <Modal title="Create signature" close={close}>
      <div className="form">
        <div className="row tabs">
          {['Draw', 'Type'].map((t) => (
            <button
              key={t}
              className={mode === t ? 'active' : ''}
              onClick={() => choose(t)}
            >
              {t}
            </button>
          ))}
          <span className="spacer" />
          <input
            type="color"
            title="Signature color"
            value={ink}
            onChange={(e) => color(e.target.value)}
          />
        </div>
        <canvas
          className="signature"
          width={900}
          height={320}
          hidden={mode === 'Type'}
          ref={pad}
          onPointerDown={(e) => stroke(e, true)}
          onPointerMove={(e) => stroke(e)}
          onPointerUp={() => (last.current = null)}
          onPointerCancel={() => (last.current = null)}
        />
        {mode === 'Type' && (
          <input
            autoFocus
            className="field note-input"
            style={{ color: ink, fontSize: 36, textAlign: 'center' }}
            placeholder="Your name"
            value={typed}
            onChange={(e) => type(e.target.value)}
          />
        )}
        <p>
          Place a visual signature. This does not create a certificate-based
          digital signature.
        </p>
        <div className="row between">
          <button
            className="btn"
            onClick={() => {
              clear()
              type('')
            }}
          >
            Clear
          </button>
          <button
            className="btn primary"
            disabled={mode === 'Type' ? !typed.trim() : !dirty}
            onClick={apply}
          >
            Add signature
          </button>
        </div>
      </div>
    </Modal>
  )
}
export function SearchPdf({
  doc,
  jump,
  close,
}: {
  doc: PdfDoc
  jump: (p: number) => void
  close: () => void
}) {
  const [q, set] = useState(''),
    [hits, found] = useState<{ n: number; s: string }[]>([]),
    [searching, toggle] = useState(false)
  useEffect(() => {
    let stop = false
    const value = q.trim().toLowerCase()
    if (!value) {
      found([])
      toggle(false)
      return
    }
    toggle(true)
    const t = setTimeout(async () => {
      const matches = []
      try {
        for (let n = 1; n <= doc.numPages && !stop; n++) {
          const content = await (await doc.getPage(n)).getTextContent()
          const text = content.items
            .map((v) => ('str' in v ? v.str : ''))
            .join(' ')
          const i = text.toLowerCase().indexOf(value)
          if (i >= 0)
            matches.push({
              n,
              s: text.slice(Math.max(0, i - 34), i + value.length + 54),
            })
        }
        if (!stop) found(matches)
      } finally {
        if (!stop) toggle(false)
      }
    }, 240)
    return () => {
      clearTimeout(t)
      stop = true
    }
  }, [q, doc])
  return (
    <Modal title="Find in PDF" close={close}>
      <input
        autoFocus
        className="field"
        value={q}
        onChange={(e) => set(e.target.value)}
        placeholder="Search document text"
      />
      <div className="matches">
        {searching ? (
          <small>Searching…</small>
        ) : q && !hits.length ? (
          <small>No matching pages</small>
        ) : (
          hits.map((h) => (
            <button
              key={h.n}
              onClick={() => {
                jump(h.n)
                close()
              }}
            >
              Page {h.n} · {h.s}
            </button>
          ))
        )}
      </div>
    </Modal>
  )
}
