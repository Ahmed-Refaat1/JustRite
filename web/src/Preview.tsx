import { useState, useEffect, useRef } from 'react'
import type { Entry } from './api'
import { LockKeyhole, Presentation } from 'lucide-react'

function Sheet({ entry }: { entry: Entry }) {
  const box = useRef<HTMLDivElement>(null)
  const [failed, fail] = useState(false)
  useEffect(() => {
    let active = true,
      dispose = () => {}
    async function render() {
      const { loadPdf, raster } = await import('./render')
      if (!active) return
      const task = loadPdf('/api/files/' + entry.id)
      dispose = () => void task.destroy()
      const doc = await task.promise
      const img = await raster(await doc.getPage(1), 600)
      if (active) box.current?.replaceChildren(img)
      await task.destroy()
    }
    const watcher = new IntersectionObserver(
      ([v]) => {
        if (v.isIntersecting) {
          watcher.disconnect()
          render().catch(() => {
            if (active) fail(true)
          })
        }
      },
      { rootMargin: '250px' },
    )
    watcher.observe(box.current!)
    return () => {
      active = false
      watcher.disconnect()
      dispose()
    }
  }, [entry.id, entry.rev])
  return (
    <div className="sheet" ref={box}>
      {failed && <LockKeyhole />}
    </div>
  )
}
function Brainstorm() {
  return (
    <svg viewBox="0 0 320 182" className="drawing" fill="none">
      <defs>
        <marker
          id="tip"
          orient="auto"
          markerWidth="7"
          markerHeight="7"
          refX="5"
          refY="3"
        >
          <path
            d="M1 1 5 3 1 5"
            fill="none"
            stroke="#263148"
            strokeLinecap="round"
          />
        </marker>
      </defs>
      <g
        stroke="#263148"
        strokeWidth="1.8"
        strokeLinecap="round"
        markerEnd="url(#tip)"
      >
        <path d="M113 78q-14-1-30-23" />
        <path d="M115 110q-9 20-28 20" />
        <path d="M210 82q17-5 23-28" />
        <path d="M206 110q12 24 25 29" />
      </g>
      <g className="note-shape">
        <rect
          transform="rotate(-9 55 44)"
          x="27"
          y="17"
          width="57"
          height="52"
          rx="2"
          fill="#FFE383"
        />
        <rect
          transform="rotate(7 260 42)"
          x="235"
          y="15"
          width="57"
          height="50"
          rx="2"
          fill="#A0EAD2"
        />
        <rect
          transform="rotate(6 51 135)"
          x="26"
          y="109"
          width="57"
          height="50"
          rx="2"
          fill="#F6B4CE"
        />
        <rect
          transform="rotate(-7 264 139)"
          x="236"
          y="112"
          width="57"
          height="51"
          rx="2"
          fill="#C6B4FF"
        />
      </g>
      <g stroke="#354052" opacity=".7" strokeLinecap="round" strokeWidth="1.8">
        <path d="m38 35 32-6m-31 14 24-4m-22 12 29-5M246 30l36 4m-37 4 31 3m-33 5 23 3M36 124l31 3m-32 5 37 4m-36 5 21 2m188-13 35-5m-34 13 26-3m-26 11 32-4" />
      </g>
      <path
        d="M113 91c1-29 84-41 96-4 10 34-72 45-92 18-19-27 28-55 76-35"
        fill="#E7EFFF"
        stroke="#3264E9"
        strokeWidth="2.3"
        strokeLinecap="round"
      />
      <text x="161" y="99" fontSize="25" textAnchor="middle" fill="#162849">
        Big idea
      </text>
      <path
        d="M158 46v-13m-11 16-7-10m31 8 7-9"
        stroke="#FCA900"
        strokeWidth="3"
        strokeLinecap="round"
      />
    </svg>
  )
}
function Wireframe() {
  const screen = (left: number, i: number) => (
    <g
      key={i}
      transform={'translate(' + left + ' 29)'}
      stroke="#29344C"
      strokeWidth="1.7"
      strokeLinejoin="round"
      strokeLinecap="round"
    >
      <path
        d="M6 0Q0 0 0 7L1 123Q0 130 7 130L61 129Q68 129 68 124L67 6Q67 0 62 0Z"
        fill="#fff"
      />
      <path d="M25 6h17M8 15h10M8 18h10m35-2h7" />
      {i === 0 ? (
        <>
          <path d="m8 28 52-1-1 37-51 1Z" fill="#CDDCFF" />
          <path d="M9 63l18-18 12 10 7-8 11 13M9 77l47-1M9 85h33m-33 9h46" />
          <circle cx="44" cy="37" r="3" />
          <path d="M9 106h49v13H9z" fill="#88A8FA" />
        </>
      ) : i === 1 ? (
        <>
          {[29, 53, 77].map((y) => (
            <g transform={'translate(9 ' + y + ')'} key={y}>
              <rect width="17" height="17" rx="2" fill="#DDD1FF" />
              <path d="M24 4h24M24 11h16" />
            </g>
          ))}
          <rect x="9" y="106" width="49" height="13" fill="#AF98F5" />
        </>
      ) : (
        <>
          <circle cx="34" cy="53" r="17" fill="#BCF0DF" />
          <path d="m26 52 6 7 11-13m-26 38 33-1m-28 8h23" />
          <rect x="10" y="106" width="48" height="13" fill="#88A8FA" />
        </>
      )}
    </g>
  )
  return (
    <svg viewBox="0 0 320 182" className="drawing" fill="none">
      {[22, 126, 230].map(screen)}
      <path
        d="M97 93h20l-6-5m6 5-6 6m90-6h20l-6-6m6 6-6 6"
        stroke="#30364F"
        strokeWidth="2"
        strokeLinejoin="round"
        strokeLinecap="round"
      />
    </svg>
  )
}
export function BoardArt({ template }: { template?: string }) {
  return template === 'brainstorm' ? (
    <Brainstorm />
  ) : template === 'wireframe' ? (
    <Wireframe />
  ) : (
    <Presentation size={48} color="#9679e8" />
  )
}
export function Preview({ entry: e }: { entry: Entry }) {
  return (
    <div className={'preview ' + e.kind}>
      {e.kind === 'pdf' ? (
        <Sheet entry={e} />
      ) : e.template || e.rev === 1 ? (
        <BoardArt template={e.template} />
      ) : (
        <img
          loading="lazy"
          alt=""
          src={'/api/files/' + e.id + '/thumbnail?r=' + e.rev}
          onError={(event) => {
            event.currentTarget.src = '/board.svg'
          }}
        />
      )}
    </div>
  )
}
