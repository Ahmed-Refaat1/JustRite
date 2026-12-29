import { useState, useEffect, lazy, Suspense, type ReactNode } from 'react'
import { createRoot } from 'react-dom/client'
import {
  CircleHelp,
  Search,
  ChevronDown,
  ArrowRight,
  Upload,
  Plus,
  Ellipsis,
  LayoutGrid,
  List,
  ArrowUpRight,
  Star,
  FilePenLine,
  Copy,
  Download,
  Trash2,
  Undo2,
  X,
  Menu,
  ArrowDownWideNarrow,
  FolderOpen,
  Check,
  PanelTop,
  Command,
  Layers,
  FileText,
} from 'lucide-react'
import '@fontsource-variable/inter/index.css'
import '@fontsource/caveat/latin-600.css'
import './style.css'
import {
  asFile,
  create,
  download,
  fileRoute,
  fileSize,
  desktop,
  go,
  initials,
  list,
  newBoard,
  notify,
  pick,
  profile,
  relative,
  report,
  request,
  update,
  type Entry,
} from './api'
import { Modal, NameDialog, Spinner, FileIcon } from './ui'
import { Preview, BoardArt } from './Preview'
import { catalog, findTool, quick, type Tool } from './catalog'
import { ToolDialog, ToolIcon, ToolsGallery } from './Tools'
const Board = lazy(() => import('./Board'))
const Editor = lazy(() => import('./Editor'))
const nav = [
  ['home', 'Home'],
  ['tools', 'PDF tools'],
  ['boards', 'Whiteboards'],
  ['files', 'My files'],
]
type OpenTool = (op: string, entry?: Entry) => void
function Logo() {
  return (
    <a href="#home" className="brand row">
      <img src="/logo.svg" alt="" />
      JustRite
    </a>
  )
}
function Header({
  route,
  search,
  help,
  user,
}: {
  route: string
  search: () => void
  help: () => void
  user: () => void
}) {
  const [show, toggle] = useState(false)
  return (
    <header className="top">
      <div className="container row">
        <button
          aria-label="Menu"
          className="icon-btn mobile-only"
          onClick={() => toggle(!show)}
        >
          <Menu />
        </button>
        <Logo />
        <nav className={show ? 'open' : ''}>
          {nav.map(([slug, label]) => (
            <a
              key={slug}
              href={'#' + slug}
              className={route === slug ? 'active' : ''}
              onClick={() => toggle(false)}
            >
              {label}
            </a>
          ))}
        </nav>
        <div className="right row">
          <button
            className="search-box"
            onClick={search}
            aria-label="Search files and tools"
          >
            <Search size={18} />
            <span>Search</span>
            <kbd>
              {navigator.platform.includes('Mac') ? (
                <Command size={12} />
              ) : (
                'Ctrl'
              )}{' '}
              K
            </kbd>
          </button>
          <button className="icon-btn help" aria-label="Help" onClick={help}>
            <CircleHelp />
          </button>
          <button className="avatar" title={profile()} onClick={user}>
            {initials()}
          </button>
        </div>
      </div>
    </header>
  )
}
function Heroes({ upload }: { upload: () => void }) {
  return (
    <div className="heroes">
      <div className="hero pdf-hero">
        <img className="hero-art" src="/documents.svg" alt="" />
        <div>
          <h1>Work with PDFs</h1>
          <p>Edit, convert, and organize your PDFs.</p>
          <button className="btn primary" onClick={upload}>
            {desktop ? <FolderOpen /> : <Upload />}
            {desktop ? 'Open PDF' : 'Upload PDF'}
          </button>
        </div>
      </div>
      <div className="hero board-hero">
        <img className="hero-art" src="/board.svg" alt="" />
        <div>
          <h1>Whiteboard</h1>
          <p>
            {desktop
              ? 'Sketch, plan, and organize ideas.'
              : 'Sketch, brainstorm, and collaborate.'}
          </p>
          <button
            className="btn violet"
            onClick={() => newBoard().catch(report)}
          >
            <Plus />
            New board
          </button>
        </div>
      </div>
    </div>
  )
}
function Quick({ open }: { open: OpenTool }) {
  return (
    <section className="quick">
      <div className="section-label row between">
        <h2>Quick tools</h2>
        <a href="#tools" className="link row">
          View all tools
          <ArrowRight />
        </a>
      </div>
      <div className="shortcut-grid">
        {quick.map((t) => (
          <button key={t.op} className="shortcut" onClick={() => open(t.op)}>
            <ToolIcon tool={t} />
            {t.title}
          </button>
        ))}
      </div>
    </section>
  )
}
function SearchDialog({
  entries,
  open,
  close,
}: {
  entries: Entry[]
  open: OpenTool
  close: () => void
}) {
  const [query, change] = useState('')
  const match = (name: string) =>
    name.toLowerCase().includes(query.toLowerCase().trim())
  const found = entries.filter((f) => !f.trashed && match(f.name))
  const tools = catalog.filter((t) => match(t.title))
  function select(f: Entry) {
    go(fileRoute(f))
    close()
  }
  function tool(t: Tool) {
    close()
    open(t.op)
  }
  return (
    <Modal title="Search workspace" close={close}>
      <input
        className="field"
        autoFocus
        placeholder="Search files and tools"
        value={query}
        onChange={(e) => change(e.target.value)}
        onKeyDown={(e) => {
          if (e.key === 'Enter')
            found[0] ? select(found[0]) : tools[0] && tool(tools[0])
        }}
      />
      <div className="matches">
        {found.length > 0 && <small>Files</small>}
        {found.slice(0, 8).map((f) => (
          <button key={f.id} onClick={() => select(f)}>
            <FileIcon kind={f.kind} />
            <span className="ellipsis">{f.name}</span>
            <ArrowUpRight />
          </button>
        ))}
        {tools.length > 0 && <small>PDF tools</small>}
        {tools.slice(0, 14).map((t) => (
          <button key={t.op} onClick={() => tool(t)}>
            <ToolIcon tool={t} />
            {t.title}
            <ArrowUpRight />
          </button>
        ))}
        {!tools.length && !found.length && <p>No results found.</p>}
      </div>
    </Modal>
  )
}

function Popup({
  children,
  close,
  position,
}: {
  children: ReactNode
  close: () => void
  position?: React.CSSProperties
}) {
  useEffect(() => {
    function key(e: KeyboardEvent) {
      if (e.key === 'Escape') close()
    }
    window.addEventListener('keydown', key)
    window.addEventListener('resize', close)
    window.addEventListener('scroll', close, true)
    return () => {
      window.removeEventListener('keydown', key)
      window.removeEventListener('resize', close)
      window.removeEventListener('scroll', close, true)
    }
  }, [close])
  return (
    <>
      <div className="dismiss" onClick={close} />
      <div className="popover" role="menu" style={position} onClick={close}>
        {children}
      </div>
    </>
  )
}
function Files({
  items,
  mode,
  reload,
}: {
  items: Entry[]
  mode: string
  reload: () => void
}) {
  const [filter, choose] = useState('All files'),
    [sort, order] = useState('Last modified')
  const [view, layout] = useState(localStorage.getItem('jr-view') || 'grid')
  const [popup, show] = useState(''),
    [rename, setName] = useState<Entry>(),
    [remove, confirm] = useState<Entry>()
  const [menu, setMenu] = useState<{
    file: Entry
    style: React.CSSProperties
  }>()
  const boards = mode === 'boards',
    home = mode === 'home'
  const visible = items.filter((e) =>
    filter === 'Trash'
      ? e.trashed
      : !e.trashed &&
        (boards
          ? e.kind === 'board'
          : filter === 'PDFs'
            ? e.kind === 'pdf'
            : filter === 'Whiteboards'
              ? e.kind === 'board'
              : filter === 'Starred'
                ? e.starred
                : true),
  )
  if (sort === 'Name') visible.sort((a, b) => a.name.localeCompare(b.name))
  if (sort === 'Size') visible.sort((a, b) => b.size - a.size)
  const files = home ? visible.slice(0, 8) : visible
  const close = () => {
    show('')
    setMenu(undefined)
  }
  function patch(f: Entry, patch: Partial<Entry>) {
    update(f.id, patch).then(reload).catch(report)
  }
  async function duplicate(f: Entry) {
    const file = await asFile(f)
    const copy = await create(
      f.name.replace(/(\.pdf)?$/i, ' copy$1'),
      f.kind,
      file,
    )
    if (f.kind === 'board' && f.rev > 1) {
      const thumb = await fetch('/api/files/' + f.id + '/thumbnail')
      if (thumb.ok)
        await request('files/' + copy.id + '/thumbnail?rev=1', {
          method: 'PUT',
          body: await thumb.blob(),
        })
    }
    reload()
    notify('Copy saved to My files')
  }
  function menuAt(f: Entry, x: number, y: number) {
    setMenu({
      file: f,
      style: {
        position: 'fixed',
        right: Math.max(12, innerWidth - x - 14),
        top: y > innerHeight - 255 ? Math.max(12, y - 238) : y + 16,
      },
    })
  }
  const active = menu?.file
  return (
    <section className="file-section">
      <div className="section-label row between">
        <h2>{home ? 'Recent files' : boards ? 'Your boards' : 'Files'}</h2>
        <div className="row controls">
          {!boards && (
            <div className="dropdown">
              <button className="filter row" onClick={() => show('types')}>
                {filter}
                <ChevronDown />
              </button>
              {popup === 'types' && (
                <Popup close={close}>
                  {[
                    'All files',
                    'PDFs',
                    'Whiteboards',
                    'Starred',
                    ...(home ? [] : ['Trash']),
                  ].map((t) => (
                    <button key={t} onClick={() => choose(t)}>
                      {t}
                      {filter === t && <Check />}
                    </button>
                  ))}
                </Popup>
              )}
            </div>
          )}
          {!home && (
            <div className="dropdown">
              <button
                className="icon-btn"
                title={'Sort by ' + sort}
                onClick={() => show('sort')}
              >
                <ArrowDownWideNarrow />
              </button>
              {popup === 'sort' && (
                <Popup close={close}>
                  {['Last modified', 'Name', 'Size'].map((t) => (
                    <button key={t} onClick={() => order(t)}>
                      {t}
                      {sort === t && <Check />}
                    </button>
                  ))}
                </Popup>
              )}
            </div>
          )}
          <div className="toggle row">
            {(['grid', 'list'] as const).map((v) => (
              <button
                key={v}
                aria-label={v + ' view'}
                aria-pressed={view === v}
                onClick={() => {
                  layout(v)
                  localStorage.setItem('jr-view', v)
                }}
              >
                {v === 'grid' ? <LayoutGrid /> : <List />}
              </button>
            ))}
          </div>
        </div>
      </div>
      {!files.length ? (
        <div className="empty">
          <FolderOpen />
          <b>{filter === 'Trash' ? 'Trash is empty' : 'No files here yet'}</b>
          <span>
            {filter === 'Starred'
              ? 'Star a file from its menu to see it here.'
              : filter !== 'Trash'
                ? 'Upload a PDF or start a new board.'
                : ''}
          </span>
        </div>
      ) : (
        <div className={'files ' + view}>
          {files.map((f) => (
            <article
              key={f.id}
              className="file"
              onContextMenu={(e) => {
                e.preventDefault()
                menuAt(f, e.clientX, e.clientY)
              }}
            >
              <a
                className="open-file"
                href={'#' + fileRoute(f)}
                onClick={(e) => {
                  if (f.trashed) {
                    e.preventDefault()
                    notify('Restore this file to open it')
                  }
                }}
                title={f.name}
              >
                {view === 'grid' && <Preview entry={f} />}
                <div className="metadata row">
                  <FileIcon kind={f.kind} />
                  <div className="meta">
                    <b className="ellipsis">{f.name}</b>
                    <small>{relative(f.modified)}</small>
                  </div>
                  {view === 'list' && (
                    <small className="size">{fileSize(f.size)}</small>
                  )}
                </div>
              </a>
              {f.starred && (
                <button
                  className="starred"
                  title="Remove star"
                  onClick={() => patch(f, { starred: false })}
                >
                  <Star fill="#FFBE36" color="#ffad00" size={16} />
                </button>
              )}
              <button
                className="icon-btn more"
                aria-label={'More options for ' + f.name}
                onClick={(e) => {
                  const r = e.currentTarget.getBoundingClientRect()
                  menuAt(f, r.x + 16, r.y + 16)
                }}
              >
                <Ellipsis />
              </button>
            </article>
          ))}
        </div>
      )}
      {home && visible.length > 8 && (
        <a href="#files" className="link row center all-link">
          View all files
          <ArrowRight />
        </a>
      )}
      {menu && active && (
        <Popup close={close} position={menu.style}>
          {active.trashed ? (
            <>
              <button onClick={() => patch(active, { trashed: false })}>
                <Undo2 />
                Restore
              </button>
              <button className="danger" onClick={() => confirm(active)}>
                <Trash2 />
                Delete forever
              </button>
            </>
          ) : (
            <>
              <button onClick={() => setName(active)}>
                <FilePenLine />
                Rename
              </button>
              <button
                onClick={() => patch(active, { starred: !active.starred })}
              >
                <Star />
                {active.starred ? 'Remove star' : 'Star'}
              </button>
              <button onClick={() => duplicate(active).catch(report)}>
                <Copy />
                Duplicate
              </button>
              <button
                onClick={() =>
                  asFile(active)
                    .then((f) =>
                      download(
                        f,
                        active.kind === 'board'
                          ? active.name + '.justrite'
                          : f.name,
                      ),
                    )
                    .catch(report)
                }
              >
                <Download />
                {desktop ? 'Save as…' : 'Download'}
              </button>
              <button
                className="danger"
                onClick={() => {
                  patch(active, { trashed: true })
                  notify('Moved to My files → Trash')
                }}
              >
                <Trash2 />
                Move to trash
              </button>
            </>
          )}
        </Popup>
      )}
      {rename && (
        <NameDialog
          name={rename.name}
          title="Rename file"
          submit={(n) => patch(rename, { name: n })}
          close={() => setName(undefined)}
        />
      )}
      {remove && (
        <Modal
          title="Permanently delete file?"
          close={() => confirm(undefined)}
        >
          <p>{remove.name} cannot be recovered after deletion.</p>
          <div className="row end">
            <button className="btn" onClick={() => confirm(undefined)}>
              Cancel
            </button>
            <button
              className="btn red"
              onClick={() =>
                request('files/' + remove.id, { method: 'DELETE' })
                  .then(() => {
                    confirm(undefined)
                    reload()
                  })
                  .catch(report)
              }
            >
              Delete forever
            </button>
          </div>
        </Modal>
      )}
    </section>
  )
}

function App() {
  const [hash, route] = useState(location.hash)
  const [page, id, action] = hash.slice(1).split('/')
  const section = page || 'home'
  const [files, set] = useState<Entry[] | null>(null),
    [modal, dialog] = useState(''),
    [toast, message] = useState('')
  const [tool, choose] = useState<{ t: Tool; source?: Entry }>()
  const [drag, setDrag] = useState(false)
  const editing = ['pdf', 'board'].includes(section)
  const reload = () => list().then(set).catch(report)
  const open: OpenTool = (op, source) => choose({ t: findTool(op), source })
  const close = () => dialog('')
  useEffect(() => {
    const nav = () => {
      if (
        !window.dispatchEvent(new Event('jr-navigate', { cancelable: true }))
      ) {
        history.replaceState(null, '', hash)
        return
      }
      route(location.hash)
      close()
      choose(undefined)
      scrollTo(0, 0)
    }
    const key = (e: KeyboardEvent) => {
      if (
        desktop &&
        e.ctrlKey &&
        !e.shiftKey &&
        !e.altKey &&
        !e.defaultPrevented
      ) {
        const letter = e.key.toLowerCase()
        if (letter === 'o' || letter === 'n') {
          e.preventDefault()
          if (letter === 'n') newBoard().catch(report)
          else
            pick('.pdf,.excalidraw,.justrite', true).then(upload).catch(report)
          return
        }
      }
      if (!editing && e.key.toLowerCase() === 'k' && (e.ctrlKey || e.metaKey)) {
        e.preventDefault()
        dialog('search')
      }
    }
    let timer = 0
    const alert = (event: Event) => {
      message((event as CustomEvent).detail)
      clearTimeout(timer)
      timer = window.setTimeout(() => message(''), 4500)
    }
    window.addEventListener('hashchange', nav)
    window.addEventListener('keydown', key)
    window.addEventListener('jr-message', alert)
    return () => {
      clearTimeout(timer)
      window.removeEventListener('hashchange', nav)
      window.removeEventListener('keydown', key)
      window.removeEventListener('jr-message', alert)
    }
  }, [editing, hash])
  useEffect(() => {
    if (desktop) window.ipc?.postMessage('ready')
  }, [])
  useEffect(() => {
    void reload()
    if (!editing) window.addEventListener('focus', reload)
    return () => window.removeEventListener('focus', reload)
  }, [hash])
  async function upload(input?: File[]) {
    const files = input || (await pick('.pdf', true))
    for (const f of files) {
      const board = /\.(justrite|excalidraw)$/i.test(f.name)
      const saved = await create(
        f.name.replace(/\.(justrite|excalidraw)$/i, ''),
        board ? 'board' : 'pdf',
        f,
      )
      if (files.length === 1) go(fileRoute(saved))
    }
    if (files.length > 1) {
      notify('Files added to your workspace')
      await reload()
    }
  }
  const uploadPdf = () => upload().catch(report)
  const current = files?.find((f) => f.id === id)
  const start = () => newBoard().catch(report)
  return (
    <>
      {editing ? (
        <Suspense fallback={<Spinner />}>
          {!files ? (
            <Spinner />
          ) : current ? (
            current.kind === 'pdf' ? (
              <Editor key={id} file={current} action={action} tool={open} />
            ) : (
              <Board file={current} key={id} />
            )
          ) : (
            <Missing id={id} refresh={reload} />
          )}
        </Suspense>
      ) : (
        <div
          onDragOver={(e) => {
            if (!tool && e.dataTransfer.types.includes('Files')) {
              e.preventDefault()
              setDrag(true)
            }
          }}
          onDrop={(e) => {
            e.preventDefault()
            setDrag(false)
            if (!tool) upload(Array.from(e.dataTransfer.files)).catch(report)
          }}
        >
          <Header
            route={section}
            search={() => dialog('search')}
            help={() => dialog('help')}
            user={() => dialog('user')}
          />
          <main className="container">
            {section === 'tools' ? (
              <ToolsGallery open={open} />
            ) : (
              <>
                {section === 'home' ? (
                  <>
                    <Heroes upload={uploadPdf} />
                    <Quick open={open} />
                  </>
                ) : (
                  <>
                    <div className="row between page-title">
                      <h1>
                        {section === 'boards' ? 'Whiteboards' : 'My files'}
                      </h1>
                      <div className="row wrap">
                        {section === 'boards' ? (
                          <button
                            className="btn"
                            onClick={() =>
                              pick('.excalidraw,.justrite')
                                .then(upload)
                                .catch(report)
                            }
                          >
                            <Upload />
                            Import
                          </button>
                        ) : (
                          <button className="btn" onClick={uploadPdf}>
                            {desktop ? <FolderOpen /> : <Upload />}
                            {desktop ? 'Open PDF' : 'Upload PDF'}
                          </button>
                        )}
                        <button className="btn primary" onClick={start}>
                          <Plus />
                          New board
                        </button>
                      </div>
                    </div>
                    {section === 'boards' && (
                      <section>
                        <h2>Start from a template</h2>
                        <div className="templates">
                          {['brainstorm', 'wireframe', 'kanban', 'retro'].map(
                            (t, i) => (
                              <button
                                key={t}
                                onClick={() => newBoard(t).catch(report)}
                              >
                                <div className="preview board">
                                  {i < 2 ? (
                                    <BoardArt template={t} />
                                  ) : (
                                    <div className={'mini-board ' + t}>
                                      {Array.from({ length: 6 }, (_, j) => (
                                        <i key={j} />
                                      ))}
                                    </div>
                                  )}
                                </div>
                                <b>
                                  {
                                    [
                                      'Brainstorm',
                                      'App wireframes',
                                      'Kanban',
                                      'Retrospective',
                                    ][i]
                                  }
                                </b>
                              </button>
                            ),
                          )}
                        </div>
                      </section>
                    )}
                  </>
                )}
                {files ? (
                  <Files
                    key={section}
                    items={files}
                    mode={section}
                    reload={reload}
                  />
                ) : (
                  <Spinner />
                )}
              </>
            )}
          </main>
          {drag && (
            <div className="drag-area" onDragLeave={() => setDrag(false)}>
              <div>
                <Upload />
                Drop PDFs or boards here
              </div>
            </div>
          )}
        </div>
      )}
      {modal === 'search' && (
        <SearchDialog entries={files || []} close={close} open={open} />
      )}
      {modal === 'help' && (
        <Modal title="JustRite help" close={close}>
          <div className="help-content">
            <h3>
              <FileText /> PDF tools
            </h3>
            <p>
              {desktop
                ? 'Open a PDF to work on a local copy. Save as writes a separate file to the folder you choose.'
                : 'Upload a PDF to read, edit or sign it. Choose a tool to process files without adding the originals to your workspace.'}
            </p>
            <h3>
              <PanelTop /> Whiteboards
            </h3>
            <p>
              {desktop
                ? 'Press Ctrl + N to start a board. Your edits save automatically. Save a copy includes comments and votes. Export the drawing as an Excalidraw file, PDF, SVG or PNG.'
                : 'Use the mouse wheel to pan and Ctrl or ⌘ with the wheel to zoom. Press ? on a board for shortcuts. Share its link with people who have access to this server.'}
            </p>
            <h3>
              <Layers /> Workspace
            </h3>
            <p>
              {desktop
                ? 'Use Ctrl + O to open PDFs and boards, and Ctrl + K to search My files. JustRite stores copies in %LOCALAPPDATA%\\JustRite\\Workspace.'
                : 'Search with Ctrl or ⌘ + K. Files live on this JustRite server and are shared by everyone who can access it.'}{' '}
              Open My files and select Trash to restore deleted items.
            </p>
            {desktop && (
              <>
                <h3>
                  <CircleHelp />
                  Windows tools
                </h3>
                <p>
                  English OCR is included. Office files need LibreOffice.
                  Markdown and PowerPoint exports may also need Pandoc. Install
                  Ghostscript for grayscale or PDF/A output and pdfsig for
                  signature inspection.
                </p>
              </>
            )}
          </div>
        </Modal>
      )}
      {modal === 'user' && (
        <NameDialog
          title="Your board display name"
          name={profile()}
          close={close}
          submit={(s) => localStorage.setItem('jr-name', s)}
        />
      )}
      {tool && (
        <ToolDialog
          tool={tool.t}
          source={tool.source}
          entries={files || []}
          close={() => choose(undefined)}
        />
      )}
      {toast && (
        <div className="toast row" role="status">
          {toast}
          <button onClick={() => message('')}>
            <X size={17} />
          </button>
        </div>
      )}
    </>
  )
}
function Missing({ id, refresh }: { id: string; refresh: () => void }) {
  const [ready, set] = useState(false)
  useEffect(() => {
    const t = setTimeout(() => set(true), 900)
    return () => clearTimeout(t)
  }, [id])
  return ready ? (
    <div className="empty">
      <h2>File unavailable</h2>
      <button className="btn" onClick={refresh}>
        Retry
      </button>
      <a className="link" href="#home">
        Back to workspace
      </a>
    </div>
  ) : (
    <Spinner />
  )
}
createRoot(document.getElementById('root')!).render(<App />)
