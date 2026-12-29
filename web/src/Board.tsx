import { useState, useEffect, useRef } from 'react'
import {
  Excalidraw,
  convertToExcalidrawElements,
  serializeAsJSON,
  exportToBlob,
  exportToSvg,
  restoreElements,
  CaptureUpdateAction,
  reconcileElements,
} from '@excalidraw/excalidraw'
import type {
  ExcalidrawImperativeAPI as API,
  BinaryFiles,
  BinaryFileData,
  ExcalidrawProps,
} from '@excalidraw/excalidraw/types'
import type {
  OrderedExcalidrawElement as Element,
  FileId,
} from '@excalidraw/excalidraw/element/types'
import '@excalidraw/excalidraw/index.css'
import {
  Download,
  Link2,
  Timer,
  MessageSquare,
  StickyNote,
  LayoutTemplate,
  Maximize,
  SmilePlus,
  ThumbsUp,
  Paperclip,
  Presentation,
  Users,
  ArrowRight,
  ArrowLeft,
  Plus,
  Share2,
  Save,
  FileText,
  Send,
  Grid2x2,
  FolderPlus,
  Upload,
} from 'lucide-react'
import {
  ApiError,
  desktop,
  list,
  asFile,
  create,
  download,
  errorText,
  local,
  notify,
  pick,
  processFiles,
  profile,
  report,
  request,
  save,
  go,
  type Entry,
} from './api'
import { Modal, EditorBar, Spinner } from './ui'
import { sticky, template, paper } from './templates'
import './board.css'

type Post = {
  id: string
  name: string
  message: string
  element?: string
  vote?: boolean
}
type Scene = {
  elements: readonly Element[]
  files: BinaryFiles
  appState: { viewBackgroundColor: string }
  posts: Post[]
  template?: string
}
type Initial = { scene: Scene; rev: number; seed: boolean }
async function readScene(id: string): Promise<Initial> {
  const r = await request('files/' + id)
  const raw = await r.json()
  const seed = !!raw.template
  const elements = seed
    ? template(raw.template)
    : restoreElements(raw.elements, null, { repairBindings: true })
  // Allocate template element IDs once so simultaneous first opens use the same scene.
  if (seed) {
    try {
      const saved = await save(
        id,
        Number(r.headers.get('x-revision')),
        JSON.stringify({ elements, files: {} }),
      )
      return {
        scene: {
          elements,
          files: {},
          appState: { viewBackgroundColor: '#ffffff' },
          posts: [],
        },
        rev: saved.rev,
        seed: true,
      }
    } catch (e) {
      if (e instanceof ApiError && e.status === 409) return readScene(id)
      throw e
    }
  }
  return {
    scene: {
      elements,
      files: raw.files || {},
      appState: {
        viewBackgroundColor: raw.appState?.viewBackgroundColor || '#ffffff',
      },
      posts: raw.posts || [],
    },
    rev: Number(r.headers.get('x-revision')),
    seed,
  }
}
function fingerprint(elements: readonly Element[], bg: string) {
  return (
    bg +
    '|' +
    elements.map((e) => e.id + ':' + e.version + ':' + e.versionNonce).join(',')
  )
}
function exportOpts(api: API) {
  return {
    elements: api.getSceneElements(),
    appState: {
      ...api.getAppState(),
      exportBackground: true,
      exportWithDarkMode: false,
    },
    files: api.getFiles(),
  }
}
async function thumbnail(id: string, rev: number, api: API) {
  if (!api.getSceneElements().length) return
  const blob = await exportToBlob({
    ...exportOpts(api),
    maxWidthOrHeight: 600,
    exportPadding: 18,
  })
  await request('files/' + id + '/thumbnail?rev=' + rev, {
    method: 'PUT',
    body: blob,
  })
}
function BoardSession({ file, initial }: { file: Entry; initial: Initial }) {
  const [bulk, bulkSet] = useState(false)
  const [pdfs, library] = useState<Entry[]>([])
  const [api, connect] = useState<API>(),
    [status, show] = useState('Saved')
  const [panel, panelSet] = useState(''),
    [ink, setInk] = useState(paper[0]),
    [text, write] = useState('')
  const [posts, thread] = useState(initial.scene.posts),
    [peerCount, count] = useState(0)
  const [present, presentation] = useState(false),
    [slide, slideSet] = useState(0)
  const [end, setEnd] = useState(0),
    [seconds, tick] = useState(0),
    [mins, setMins] = useState(5)
  const [reaction, react] = useState(''),
    [busy, busySet] = useState(false)
  const [online, onlineSet] = useState(false)
  const latest = useRef(initial.scene),
    rev = useRef(initial.rev),
    ready = useRef(false)
  const signature = useRef(''),
    pending = useRef(false),
    saving = useRef(false),
    active = useRef(true)
  const scheduled = useRef(0),
    socket = useRef<WebSocket | null>(null),
    recent = useRef(0),
    rx = useRef(0)
  const close = () => {
    panelSet('')
    write('')
    bulkSet(false)
  }
  const open = (name: string) => {
    panelSet(name)
    write('')
  }
  const link = location.href
  function send(data: object) {
    const ws = socket.current
    if (ws?.readyState === 1)
      ws.send(JSON.stringify({ ...data, name: profile() }))
  }
  function pop(emoji: string) {
    react(emoji)
    clearTimeout(rx.current)
    rx.current = window.setTimeout(() => react(''), 1700)
  }
  function queue() {
    pending.current = true
    show('Saving…')
    clearTimeout(scheduled.current)
    scheduled.current = window.setTimeout(flush, 330)
  }
  async function sync() {
    if (!api) return
    const remote = await readScene(file.id)
    if (remote.rev <= rev.current) return
    const incoming = remote.scene
    const local = latest.current
    const elements = reconcileElements(
      local.elements,
      incoming.elements as Parameters<typeof reconcileElements>[1],
      api.getAppState(),
    )
    const posts = Array.from(
      new Map(
        [...incoming.posts, ...local.posts].map((p) => [p.id, p]),
      ).values(),
    )
    const appState = pending.current ? local.appState : incoming.appState
    rev.current = remote.rev
    latest.current = {
      elements,
      files: { ...incoming.files, ...local.files },
      appState,
      posts,
    }
    signature.current = fingerprint(elements, appState.viewBackgroundColor)
    if (active.current) {
      thread(posts)
      api.addFiles(
        Object.values(incoming.files).filter((f) => !local.files[f.id]),
      )
      api.updateScene({
        elements,
        appState,
        captureUpdate: CaptureUpdateAction.NEVER,
      })
    }
  }
  async function flush() {
    if (saving.current || !pending.current || !api) return
    saving.current = true
    pending.current = false
    try {
      const result = await save(
        file.id,
        rev.current,
        JSON.stringify(latest.current),
      )
      rev.current = Math.max(rev.current, result.rev)
      if (!pending.current) {
        show('Saved')
        void thumbnail(file.id, result.rev, api).catch(() => {})
      }
    } catch (e) {
      pending.current = true
      if (e instanceof ApiError && e.status === 409) {
        try {
          await sync()
        } catch {
          show('Sync failed')
          saving.current = false
          if (active.current) scheduled.current = window.setTimeout(flush, 3500)
          return
        }
      } else {
        show('Save failed')
        report(e)
        saving.current = false
        if (active.current) scheduled.current = window.setTimeout(flush, 5000)
        return
      }
    }
    saving.current = false
    if (pending.current) void flush()
  }
  useEffect(() => {
    if (!api) return
    active.current = true
    const initialFit = window.setTimeout(() => {
      if (initial.scene.elements.length)
        api.scrollToContent(undefined, {
          fitToContent: true,
          viewportZoomFactor: 0.76,
          maxZoom: 1.3,
        })
    }, 180)
    const peers = new Map()
    let timer = 0
    function start() {
      const ws = new WebSocket(
        (location.protocol === 'https:' ? 'wss:' : 'ws:') +
          '//' +
          location.host +
          '/api/live/' +
          file.id,
      )
      socket.current = ws
      ws.onopen = () => {
        onlineSet(true)
        send({ type: 'hello' })
      }
      ws.onmessage = (e) => {
        if (!active.current) return
        const msg = JSON.parse(e.data)
        if (msg.type === 'revision') {
          if (msg.rev > rev.current && !saving.current)
            void sync().catch(report)
          return
        }
        if (msg.type === 'timer') {
          setEnd(Number(msg.end))
          return
        }
        if (msg.type === 'reaction') {
          pop(String(msg.emoji).slice(0, 8))
          return
        }
        if (msg.type === 'leave') peers.delete(msg.peer)
        if (msg.type === 'hello' || msg.type === 'cursor') {
          if (typeof msg.name !== 'string') return
          const pointer = msg.pointer
          if (
            pointer &&
            (!Number.isFinite(pointer.x) || !Number.isFinite(pointer.y))
          )
            return
          peers.set(msg.peer, {
            username: msg.name.slice(0, 80),
            pointer,
            button: msg.button === 'down' ? 'down' : 'up',
          })
          if (msg.type === 'hello') send({ type: 'cursor' })
        }
        count(peers.size)
        api!.updateScene({ collaborators: new Map(peers) })
      }
      ws.onclose = () => {
        if (!active.current) return
        onlineSet(false)
        count(0)
        peers.clear()
        api!.updateScene({ collaborators: new Map() })
        timer = window.setTimeout(start, 2600)
      }
    }
    start()
    function guard(event: BeforeUnloadEvent) {
      if (pending.current || saving.current) {
        void flush()
        event.preventDefault()
        event.returnValue = true
      }
    }
    const protect = (event: Event) => {
      if (pending.current || saving.current) {
        if (
          !window.confirm(
            'This board is still saving. Leave and risk losing recent edits?',
          )
        ) {
          event.preventDefault()
          void flush()
        }
      }
    }
    if (desktop) window.addEventListener('jr-navigate', protect)
    window.addEventListener('beforeunload', guard)
    const poll = window.setInterval(() => {
      if (!document.hidden && socket.current?.readyState !== 1)
        void sync().catch(() => {})
    }, 5000)
    return () => {
      active.current = false
      clearInterval(poll)
      clearTimeout(timer)
      clearTimeout(initialFit)
      clearTimeout(scheduled.current)
      window.removeEventListener('jr-navigate', protect)
      window.removeEventListener('beforeunload', guard)
      socket.current?.close()
      void flush()
    }
  }, [api])
  const onChange: NonNullable<ExcalidrawProps['onChange']> = (
    elements,
    state,
    files,
  ) => {
    if (!api || state.isLoading) return
    const key = fingerprint(elements, state.viewBackgroundColor)
    if (key === signature.current) return
    signature.current = key
    latest.current = {
      elements,
      appState: { viewBackgroundColor: state.viewBackgroundColor },
      files,
      posts: latest.current.posts,
    }
    if (!ready.current) {
      ready.current = true
      if (initial.seed)
        void thumbnail(file.id, rev.current, api).catch(() => {})
      if (elements.length === initial.scene.elements.length) return
    }
    queue()
  }
  useEffect(() => {
    function update() {
      const remaining = Math.max(0, Math.ceil((end - Date.now()) / 1000))
      tick(remaining)
      if (end && !remaining) {
        setEnd(0)
        notify('Time is up')
      }
    }
    update()
    if (end) {
      const t = setInterval(update, 500)
      return () => clearInterval(t)
    }
  }, [end])
  function countdown(value: number) {
    setEnd(value)
    send({ type: 'timer', end: value })
    close()
  }
  function center() {
    const s = api!.getAppState()
    return {
      x: s.width / 2 / s.zoom.value - s.scrollX,
      y: s.height / 2 / s.zoom.value - s.scrollY,
    }
  }
  function add(elements: Element[], fit = false) {
    if (!api) return
    api.updateScene({
      elements: [...api.getSceneElementsIncludingDeleted(), ...elements],
      appState: {
        selectedElementIds: Object.fromEntries(
          elements
            .filter((e) => e.type !== 'text' || !e.containerId)
            .map((e) => [e.id, true]),
        ),
      },
      captureUpdate: CaptureUpdateAction.IMMEDIATELY,
    })
    api.setActiveTool({ type: 'selection' })
    if (fit)
      api.scrollToContent(elements, {
        fitToContent: true,
        viewportZoomFactor: 0.8,
        maxZoom: 1.2,
      })
    close()
  }
  function addNote() {
    const p = center()
    const lines = text
      .trim()
      .split('\n')
      .map((s) => s.trim())
      .filter(Boolean)
    if (!bulk || lines.length < 2) {
      add(sticky(p.x, p.y, text.trim() || 'Double-click to edit', ink))
      return
    }
    const cols = Math.ceil(Math.sqrt(lines.length))
    const notes = lines.flatMap((s, i) =>
      sticky(
        p.x + ((i % cols) - Math.floor(cols / 2)) * 185,
        p.y + Math.floor(i / cols) * 165,
        s,
        ink,
      ),
    )
    add(notes, true)
  }
  function addTemplate(t: string) {
    const p = center()
    add(template(t, p.x - 416, p.y - 235), true)
  }
  function post(vote = false) {
    if (!api) return
    const element = Object.keys(api.getAppState().selectedElementIds)[0]
    if (vote && !element) {
      notify('Select an object on the board to vote for it.')
      return
    }
    if (!vote && !text.trim()) return
    const posts = [
      ...latest.current.posts,
      {
        id: crypto.randomUUID(),
        name: profile(),
        message: vote ? 'Voted for an object' : text.trim(),
        element,
        vote,
      },
    ]
    latest.current = { ...latest.current, posts }
    thread(posts)
    write('')
    queue()
  }
  function focus(id: string) {
    const el = api?.getSceneElements().find((e) => e.id === id)
    if (el && api) {
      api.scrollToContent(el, { animate: true })
      api.updateScene({ appState: { selectedElementIds: { [id]: true } } })
      close()
    }
  }
  function showSlide(n: number) {
    const frames =
      api
        ?.getSceneElements()
        .filter((e) => e.type === 'frame')
        .sort((a, b) => a.x - b.x) || []
    const index = frames.length ? (n + frames.length) % frames.length : 0
    slideSet(index)
    api?.scrollToContent(frames[index], {
      fitToContent: true,
      viewportZoomFactor: 0.86,
      animate: true,
      maxZoom: 2,
    })
  }
  function presentToggle() {
    presentation(!present)
    if (!present) showSlide(0)
  }
  useEffect(() => {
    if (!present) return
    function key(e: KeyboardEvent) {
      if (e.key === 'Escape') presentation(false)
      if (e.key === 'ArrowRight') showSlide(slide + 1)
      if (e.key === 'ArrowLeft') showSlide(slide - 1)
    }
    window.addEventListener('keydown', key)
    return () => window.removeEventListener('keydown', key)
  }, [present, slide])
  async function exportBoard(format: string) {
    if (!api) return
    const opts = exportOpts(api)
    if (format === 'excalidraw')
      download(
        new Blob(
          [
            serializeAsJSON(
              opts.elements,
              api.getAppState(),
              opts.files,
              'local',
            ),
          ],
          { type: 'application/json' },
        ),
        file.name + '.excalidraw',
      )
    else {
      if (!opts.elements.length)
        throw new Error('Draw something before exporting.')
      if (format === 'svg')
        download(
          new Blob([(await exportToSvg(opts)).outerHTML], {
            type: 'image/svg+xml',
          }),
          file.name + '.svg',
        )
      else {
        const png = await exportToBlob({ ...opts, maxWidthOrHeight: 3000 })
        if (format === 'png') download(png, file.name + '.png')
        else {
          const pdf = await processFiles(
            [new File([png], 'board.png')],
            [{ op: 'images', options: {} }],
          )
          if (format === 'library') {
            await create(file.name + '.pdf', 'pdf', pdf)
            notify('PDF saved to My files')
          } else download(pdf, file.name + '.pdf')
        }
      }
    }
    close()
  }
  async function insertPdf(source?: Entry) {
    const input = source ? await asFile(source) : (await pick('.pdf'))[0]
    if (!input || !api) return
    close()
    busySet(true)
    try {
      const { loadPdf, raster } = await import('./render')
      const doc = await loadPdf(new Uint8Array(await input.arrayBuffer()))
        .promise
      const p = center()
      const elements: Element[] = []
      const resources = []
      let total = 0
      let y = p.y - 300
      for (let i = 1; i <= doc.numPages; i++) {
        const canvas = await raster(await doc.getPage(i), 1250)
        const id = crypto.randomUUID() as FileId
        const url = canvas.toDataURL('image/jpeg', 0.88)
        total += url.length
        if (total > 85_000_000) {
          await doc.destroy()
          throw new Error(
            'Split the PDF into smaller sections before inserting it.',
          )
        }
        const h = (560 * canvas.height) / canvas.width
        resources.push({
          id,
          created: Date.now(),
          dataURL: url as BinaryFileData['dataURL'],
          mimeType: 'image/jpeg' as const,
        })
        elements.push(
          ...convertToExcalidrawElements([
            {
              type: 'image',
              x: p.x - 280,
              y,
              width: 560,
              height: h,
              fileId: id,
              status: 'saved',
            },
          ]),
        )
        y += h + 26
      }
      await doc.destroy()
      api.addFiles(resources)
      add(elements, true)
    } finally {
      busySet(false)
    }
  }
  const clock =
    String(Math.floor(seconds / 60)).padStart(2, '0') +
    ':' +
    String(seconds % 60).padStart(2, '0')
  const controls = [
    ['note', 'Sticky note', StickyNote],
    ['templates', 'Templates', LayoutTemplate],
    ['comments', 'Comments and votes', MessageSquare],
    ['timer', 'Timer', Timer],
    ['reactions', 'Reactions', SmilePlus],
  ] as const
  const frames =
    api?.getSceneElements().filter((e) => e.type === 'frame').length || 0
  return (
    <div className="board-page">
      <EditorBar file={file} status={status}>
        {!present && (
          <>
            {!desktop && (
              <span
                className="live row"
                title={online ? 'Connected to board' : 'Connecting…'}
              >
                <Users size={16} />
                {1 + peerCount}
              </span>
            )}
            {!!end && (
              <button className="btn" onClick={() => open('timer')}>
                {clock}
              </button>
            )}
            <button
              className="icon-btn"
              title="Insert PDF pages"
              onClick={() => {
                open('pdf')
                list()
                  .then((entries) =>
                    library(
                      entries.filter((e) => e.kind === 'pdf' && !e.trashed),
                    ),
                  )
                  .catch(report)
              }}
            >
              <Paperclip />
            </button>
            <button
              className="icon-btn"
              title="Present board"
              onClick={presentToggle}
            >
              <Presentation />
            </button>
            <button
              className="btn"
              title="Export board"
              onClick={() => open('export')}
            >
              <Download />
              <span>Export</span>
            </button>
            {desktop ? (
              <button
                className="btn primary"
                title="Save a board copy with comments and votes"
                onClick={() =>
                  download(
                    new Blob([JSON.stringify(latest.current)], {
                      type: 'application/json',
                    }),
                    file.name + '.justrite',
                  )
                }
              >
                <Save />
                <span>Save a copy</span>
              </button>
            ) : (
              <button
                className="btn primary"
                title="Share board"
                onClick={() => open('share')}
              >
                <Share2 />
                <span>Share</span>
              </button>
            )}
          </>
        )}
        {present && (
          <>
            {frames > 0 && (
              <>
                <button
                  className="icon-btn"
                  aria-label="Previous frame"
                  onClick={() => showSlide(slide - 1)}
                >
                  <ArrowLeft />
                </button>
                <small>
                  {slide + 1} / {frames}
                </small>
                <button
                  className="icon-btn"
                  aria-label="Next frame"
                  onClick={() => showSlide(slide + 1)}
                >
                  <ArrowRight />
                </button>
              </>
            )}
            <button className="btn" onClick={presentToggle}>
              Exit presentation
            </button>
          </>
        )}
      </EditorBar>
      {!present && (
        <div className="board-tools row">
          {controls.map(([key, label, Icon]) => (
            <button key={key} title={label} onClick={() => open(key)}>
              <Icon />
              <span>{label === 'Comments and votes' ? 'Comments' : label}</span>
              {key === 'comments' && posts.length > 0 && <b>{posts.length}</b>}
            </button>
          ))}
          <button
            title="Fit to screen"
            onClick={() =>
              api?.scrollToContent(undefined, {
                fitToContent: true,
                viewportZoomFactor: 0.8,
                maxZoom: 1.5,
              })
            }
          >
            <Maximize />
            <span>Fit</span>
          </button>
        </div>
      )}
      <div className="board-surface">
        <Excalidraw
          excalidrawAPI={connect}
          name={file.name}
          initialData={{
            ...initial.scene,
            scrollToContent: true,
            libraryItems: local('jr-library', []),
          }}
          viewModeEnabled={present ? true : undefined}
          zenModeEnabled={present ? true : undefined}
          onLibraryChange={(items) => {
            try {
              localStorage.setItem('jr-library', JSON.stringify(items))
            } catch {
              notify('Library is too large to save locally')
            }
          }}
          aiEnabled={false}
          onChange={onChange}
          onPointerUpdate={({ pointer, button }) => {
            if (Date.now() - recent.current > 42) {
              recent.current = Date.now()
              send({ type: 'cursor', pointer, button })
            }
          }}
        />
        {reaction && <div className="reaction">{reaction}</div>}
        {busy && (
          <div className="importing">
            <Spinner label="Adding PDF pages…" />
          </div>
        )}
      </div>
      {panel === 'note' && (
        <Modal title="Sticky note" close={close}>
          <div className="form">
            <div className="row">
              {paper.map((c) => (
                <button
                  className={'swatch ' + (ink === c ? 'chosen' : '')}
                  aria-label={c}
                  key={c}
                  style={{ background: c }}
                  onClick={() => setInk(c)}
                />
              ))}
            </div>
            <textarea
              className="field note-input"
              autoFocus
              value={text}
              placeholder="Write your idea…"
              style={{ background: ink }}
              onChange={(e) => write(e.target.value)}
              onKeyDown={(e) => {
                if ((e.metaKey || e.ctrlKey) && e.key === 'Enter') addNote()
              }}
            />
            <label className="row">
              <input
                type="checkbox"
                checked={bulk}
                onChange={(e) => bulkSet(e.target.checked)}
              />
              Create one note per line
            </label>
            <button className="btn primary" onClick={addNote}>
              <Plus />
              {bulk ? 'Add sticky notes' : 'Add sticky note'}
            </button>
          </div>
        </Modal>
      )}
      {panel === 'templates' && (
        <Modal title="Insert a template" close={close}>
          {['brainstorm', 'wireframe', 'kanban', 'retro'].map((t, i) => (
            <button
              className="menu-item"
              key={t}
              onClick={() => addTemplate(t)}
            >
              <Grid2x2 />
              {['Brainstorm', 'App wireframes', 'Kanban', 'Retrospective'][i]}
            </button>
          ))}
        </Modal>
      )}
      {panel === 'timer' && (
        <Modal title="Team timer" close={close}>
          <div className="form">
            {end ? (
              <>
                <h1>{clock}</h1>
                <button className="btn" onClick={() => countdown(0)}>
                  Stop timer
                </button>
              </>
            ) : (
              <>
                <label>
                  Minutes
                  <input
                    className="field"
                    type="number"
                    value={mins}
                    min={1}
                    max={180}
                    onChange={(e) => setMins(+e.target.value)}
                  />
                </label>
                <button
                  className="btn primary"
                  disabled={mins < 1 || mins > 180}
                  onClick={() => countdown(Date.now() + mins * 60000)}
                >
                  Start timer
                </button>
              </>
            )}
          </div>
        </Modal>
      )}
      {panel === 'comments' && (
        <Modal title="Comments and votes" close={close}>
          <div className="form">
            <p>Select a shape first to attach a comment or vote to it.</p>
            <div className="discussion">
              {posts.map((p) => (
                <div key={p.id}>
                  <b>{p.name}</b>
                  <p>{p.message}</p>
                  {p.element && (
                    <button className="link" onClick={() => focus(p.element!)}>
                      View object ·{' '}
                      {
                        posts.filter((q) => q.vote && q.element === p.element)
                          .length
                      }{' '}
                      votes
                    </button>
                  )}
                </div>
              ))}
            </div>
            <textarea
              autoFocus
              className="field"
              placeholder="Add a comment"
              value={text}
              onChange={(e) => write(e.target.value)}
            />
            <div className="row between">
              <button className="btn" onClick={() => post(true)}>
                <ThumbsUp />
                Vote
              </button>
              <button
                className="btn primary"
                disabled={!text.trim()}
                onClick={() => post()}
              >
                <Send />
                Comment
              </button>
            </div>
          </div>
        </Modal>
      )}
      {panel === 'reactions' && (
        <Modal title="Send a reaction" close={close}>
          <div className="row emojis">
            {['👍', '❤️', '💡', '🎉', '👏', '😄'].map((emoji) => (
              <button
                key={emoji}
                onClick={() => {
                  send({ type: 'reaction', emoji })
                  pop(emoji)
                  close()
                }}
              >
                {emoji}
              </button>
            ))}
          </div>
        </Modal>
      )}
      {panel === 'pdf' && (
        <Modal title="Insert PDF pages" close={close}>
          <p>Each page becomes an image you can move and draw on.</p>
          <div className="matches">
            <button onClick={() => insertPdf().catch(report)}>
              <Upload />
              Upload PDF
            </button>
            {pdfs.map((f) => (
              <button
                key={f.id}
                onClick={() =>
                  insertPdf(f).catch((e) => {
                    close()
                    report(e)
                  })
                }
              >
                <FileText />
                {f.name}
              </button>
            ))}
          </div>
        </Modal>
      )}
      {panel === 'export' && (
        <Modal title="Export board" close={close}>
          <button
            className="menu-item"
            onClick={() =>
              exportBoard('library').catch((e) => {
                close()
                report(e)
              })
            }
          >
            <FolderPlus />
            Save PDF to My files
          </button>
          {['excalidraw', 'png', 'svg', 'pdf'].map((f, i) => (
            <button
              key={f}
              className="menu-item"
              onClick={() =>
                exportBoard(f).catch((e) => {
                  close()
                  report(e)
                })
              }
            >
              <Download />
              {
                [
                  'Editable Excalidraw file',
                  'PNG image',
                  'SVG vector image',
                  'PDF document',
                ][i]
              }
            </button>
          ))}
        </Modal>
      )}
      {panel === 'share' && (
        <Modal title="Share board" close={close}>
          <div className="form">
            <p>
              Anyone with access to this JustRite workspace can use this link to
              edit the board with you.
            </p>
            <input
              className="field"
              readOnly
              value={link}
              onFocus={(e) => e.target.select()}
            />
            <button
              className="btn primary"
              onClick={() =>
                navigator.clipboard
                  .writeText(link)
                  .then(() => {
                    close()
                    notify('Board link copied')
                  })
                  .catch(report)
              }
            >
              <Link2 />
              Copy link
            </button>
            <small>
              {online
                ? 'Live updates connected'
                : 'Reconnecting to live updates…'}
            </small>
          </div>
        </Modal>
      )}
    </div>
  )
}
export default function Board({ file }: { file: Entry }) {
  const [initial, set] = useState<Initial>(),
    [error, fail] = useState('')
  useEffect(() => {
    readScene(file.id)
      .then(set)
      .catch((e) => fail(errorText(e)))
  }, [file.id])
  return initial ? (
    <BoardSession file={file} initial={initial} />
  ) : error ? (
    <div className="empty">
      {error}
      <button onClick={() => go('home')}>Back to workspace</button>
    </div>
  ) : (
    <Spinner />
  )
}
