import { useState, useEffect } from 'react'
import {
  ChevronUp,
  ChevronDown,
  Upload,
  Plus,
  Trash2,
  ArrowRight,
  Download,
  ArrowLeft,
  Search,
  FolderOpen,
  CheckCircle2,
  FilePlus2,
  Play,
  Settings2,
  Files,
} from 'lucide-react'
import { catalog, categories, defaults, findTool, type Tool } from './catalog'
import { Modal, Spinner } from './ui'
import {
  asFile,
  create,
  download,
  desktop,
  errorText,
  fileRoute,
  fileSize,
  go,
  local,
  notify,
  pick,
  processFiles,
  report,
  type Entry,
  type Step,
} from './api'

export function ToolIcon({ tool: t }: { tool: Tool }) {
  const Icon = t.icon
  return (
    <span className={'tool-icon ' + t.color}>
      <Icon size={23} strokeWidth={1.9} />
    </span>
  )
}
export function ToolsGallery({ open }: { open: (op: string) => void }) {
  const [filter, set] = useState('All tools'),
    [query, search] = useState('')
  const list = catalog.filter(
    (t) =>
      (filter === 'All tools' || filter === t.category) &&
      (t.title + ' ' + t.description)
        .toLowerCase()
        .includes(query.toLowerCase()),
  )
  return (
    <>
      <div className="row between page-title">
        <h1>PDF tools</h1>
        <label className="search-box">
          <Search />
          <input
            placeholder="Search tools"
            value={query}
            onChange={(e) => search(e.target.value)}
          />
        </label>
      </div>
      <div className="row tabs">
        {['All tools', ...categories].map((x) => (
          <button
            key={x}
            onClick={() => set(x)}
            className={filter === x ? 'active' : ''}
          >
            {x}
          </button>
        ))}
      </div>
      {categories.map((c) => {
        const items = list.filter((t) => t.category === c)
        return !items.length ? null : (
          <section key={c}>
            <h2>{c}</h2>
            <div className="tool-grid">
              {items.map((t) => (
                <button
                  className="tool-card"
                  key={t.op}
                  onClick={() => open(t.op)}
                >
                  <ToolIcon tool={t} />
                  <span>
                    <b>{t.title}</b>
                    <small>{t.description}</small>
                  </span>
                </button>
              ))}
            </div>
          </section>
        )
      })}
      {!list.length && <p className="empty">No matching tools.</p>}
    </>
  )
}

const workflowTools = catalog.filter(
  (t) =>
    !t.mode &&
    !t.multi &&
    !t.output &&
    !t.accept &&
    !t.fields.some((f) => f.kind === 'password'),
)
function step(op: string) {
  return { op, options: defaults(findTool(op)) }
}
function move<T>(a: T[], i: number, j: number) {
  const b = a.slice()
  b.splice(j, 0, ...b.splice(i, 1))
  return b
}
type Recipe = { name: string; steps: Step[] }
export function ToolDialog({
  tool,
  entries,
  close,
  source,
}: {
  tool: Tool
  entries: Entry[]
  close: () => void
  source?: Entry
}) {
  const [current, set] = useState(tool)
  const [files, setFiles] = useState<File[]>([]),
    [library, show] = useState(false)
  const [steps, change] = useState<Step[]>(
    tool.mode === 'workflow'
      ? [step('numbers'), step('optimize')]
      : [step(tool.op)],
  )
  const [error, fail] = useState(''),
    [busy, loading] = useState(false),
    [result, finish] = useState<File>()
  const [text, display] = useState(''),
    [batch, setBatch] = useState(false),
    [drag, setDrag] = useState(false)
  const [recipes, store] = useState<Recipe[]>(() => local('jr-recipes', [])),
    [recipe, name] = useState('')
  const workflow = current.mode === 'workflow'
  const pdfs = entries.filter((e) => e.kind === 'pdf' && !e.trashed)
  const accept = current.accept || '.pdf'
  const multiple = current.multi || batch
  useEffect(() => {
    if (source)
      asFile(source)
        .then((f) => setFiles([f]))
        .catch(report)
  }, [source])
  function add(list: File[]) {
    if (list.length)
      setFiles((prev) => (multiple ? [...prev, ...list] : [list[0]]))
    show(false)
    fail('')
  }
  function choose(t: Tool) {
    set(t)
    change([step(t.op)])
    setFiles([])
    fail('')
    show(false)
    setBatch(false)
  }
  function saveRecipe() {
    if (!recipe.trim()) return fail('Enter a workflow name first.')
    const r = [
      { name: recipe.trim(), steps },
      ...recipes.filter((v) => v.name !== recipe.trim()),
    ]
    store(r)
    localStorage.setItem('jr-recipes', JSON.stringify(r))
    name('')
    notify('Workflow saved on this device')
  }
  async function run() {
    fail('')
    loading(true)
    try {
      if (current.mode === 'editor') {
        const f = files[0]
        const entry =
          source && source.name === f.name
            ? source
            : await create(f.name, 'pdf', f)
        close()
        go(fileRoute(entry) + '/' + current.op)
        return
      }
      const output = await processFiles(files, steps, batch)
      if (output.type.startsWith('text/')) display(await output.text())
      finish(output)
    } catch (e) {
      fail(errorText(e))
    } finally {
      loading(false)
    }
  }
  async function saveFile() {
    if (!result) return
    loading(true)
    try {
      const f = await create(result.name, 'pdf', result)
      close()
      go(fileRoute(f))
    } catch (e) {
      fail(errorText(e))
    } finally {
      loading(false)
    }
  }
  return (
    <Modal
      title={current.title}
      wide={current.mode === 'convert'}
      close={() => {
        if (!busy) close()
      }}
    >
      {busy ? (
        <Spinner label="Processing files…" />
      ) : result ? (
        <div className="form">
          <div className="success">
            <CheckCircle2 />
            <b>{desktop ? 'Ready to save' : 'Ready to download'}</b>
            <span>
              {result.name} · {fileSize(result.size)}
            </span>
          </div>
          {text && <pre>{text}</pre>}
          <div className="row wrap">
            <button
              className="btn"
              onClick={() => {
                finish(undefined)
                display('')
              }}
            >
              <ArrowLeft />
              Back
            </button>
            <span className="spacer" />
            {result.type === 'application/pdf' && (
              <button className="btn" onClick={saveFile}>
                <FilePlus2 />
                Save & open
              </button>
            )}
            <button
              className="btn primary"
              onClick={() => download(result, result.name)}
            >
              <Download />
              {desktop ? 'Save as…' : 'Download'}
            </button>
          </div>
        </div>
      ) : current.mode === 'convert' ? (
        <div className="formats">
          {catalog
            .filter((t) => t.category === 'Convert' && !t.mode)
            .map((t) => (
              <button key={t.op} className="row" onClick={() => choose(t)}>
                <ToolIcon tool={t} />
                {t.title}
              </button>
            ))}
        </div>
      ) : (
        <div className="form">
          <p>{current.description}</p>
          {workflow && recipes.length > 0 && (
            <div className="row wrap">
              {recipes.map((r) => (
                <button
                  key={r.name}
                  className="btn"
                  onClick={() => {
                    name(r.name)
                    change(r.steps)
                  }}
                >
                  <Settings2 />
                  {r.name}
                </button>
              ))}
            </div>
          )}
          {!current.multi && current.mode !== 'editor' && (
            <label className="row">
              <input
                type="checkbox"
                checked={batch}
                onChange={(e) => {
                  setBatch(e.target.checked)
                  if (!e.target.checked) setFiles(files.slice(0, 1))
                }}
              />
              <Files size={17} />
              Batch process each file
            </label>
          )}
          {files.length > 0 && (
            <div>
              {files.map((f, i) => (
                <div className="row selected-file" key={i}>
                  <b className="ellipsis">{f.name}</b>
                  <small>{fileSize(f.size)}</small>
                  <span className="spacer" />
                  {multiple && (
                    <>
                      <button
                        className="icon-btn"
                        title="Move up"
                        disabled={!i}
                        onClick={() => setFiles(move(files, i, i - 1))}
                      >
                        <ChevronUp />
                      </button>
                      <button
                        className="icon-btn"
                        title="Move down"
                        disabled={i === files.length - 1}
                        onClick={() => setFiles(move(files, i, i + 1))}
                      >
                        <ChevronDown />
                      </button>
                    </>
                  )}
                  <button
                    className="icon-btn"
                    title="Remove"
                    onClick={() => setFiles(files.filter((_, j) => j !== i))}
                  >
                    <Trash2 />
                  </button>
                </div>
              ))}
            </div>
          )}
          {(!files.length || multiple) && (
            <>
              <button
                className={
                  'drop ' +
                  (files.length ? 'small ' : '') +
                  (drag ? 'drag' : '')
                }
                onClick={() => pick(accept, multiple).then(add)}
                onDragOver={(e) => {
                  e.preventDefault()
                  setDrag(true)
                }}
                onDragLeave={() => setDrag(false)}
                onDrop={(e) => {
                  e.preventDefault()
                  setDrag(false)
                  add(Array.from(e.dataTransfer.files))
                }}
              >
                <Upload />
                {files.length
                  ? 'Add files'
                  : 'Choose ' +
                    (accept === '.pdf' ? 'PDF' : 'file') +
                    (multiple ? 's' : '')}
                {!files.length && <small>or drag and drop here</small>}
              </button>
              {pdfs.length > 0 && (accept === '.pdf' || accept === '*') && (
                <button
                  className="link row center"
                  onClick={() => show(!library)}
                >
                  <FolderOpen /> Choose from My files <ChevronDown />
                </button>
              )}
              {library && (
                <div className="library-list">
                  {pdfs.map((e) => (
                    <button
                      key={e.id}
                      className="row"
                      onClick={() =>
                        asFile(e)
                          .then((f) => add([f]))
                          .catch(report)
                      }
                    >
                      {e.name}
                    </button>
                  ))}
                </div>
              )}
            </>
          )}
          {steps.map((s, i) => {
            const t = findTool(s.op)
            return (
              <div className={'fields ' + (workflow ? 'step' : '')} key={i}>
                {workflow && (
                  <div className="row">
                    <b>{i + 1}</b>
                    <select
                      className="field"
                      aria-label="Workflow step"
                      value={s.op}
                      onChange={(e) =>
                        change(
                          steps.map((a, j) =>
                            j === i ? step(e.target.value) : a,
                          ),
                        )
                      }
                    >
                      {workflowTools.map((o) => (
                        <option key={o.op} value={o.op}>
                          {o.title}
                        </option>
                      ))}
                    </select>
                    <button
                      className="icon-btn"
                      title="Remove step"
                      disabled={steps.length === 1}
                      onClick={() => change(steps.filter((_, j) => j !== i))}
                    >
                      <Trash2 />
                    </button>
                  </div>
                )}
                {t.fields.map((f) => {
                  function setValue(value: string) {
                    change(
                      steps.map((a, j) =>
                        j !== i
                          ? a
                          : {
                              ...s,
                              options: {
                                ...s.options,
                                [f.key]:
                                  typeof f.value === 'number'
                                    ? Number(value)
                                    : value,
                              },
                            },
                      ),
                    )
                  }
                  const props = { className: 'field', value: s.options[f.key] }
                  return (
                    <label key={f.key}>
                      {f.label}
                      {f.choices ? (
                        <select
                          {...props}
                          onChange={(e) => setValue(e.target.value)}
                        >
                          {f.choices.map((o) => (
                            <option key={o}>{o}</option>
                          ))}
                        </select>
                      ) : f.kind === 'textarea' ? (
                        <textarea
                          {...props}
                          rows={4}
                          onChange={(e) => setValue(e.target.value)}
                        />
                      ) : (
                        <input
                          {...props}
                          type={
                            typeof f.value === 'number'
                              ? 'number'
                              : f.kind || 'text'
                          }
                          onChange={(e) => setValue(e.target.value)}
                        />
                      )}
                    </label>
                  )
                })}
              </div>
            )
          })}
          {workflow && (
            <>
              <button
                className="btn"
                disabled={steps.length >= 16}
                onClick={() => change([...steps, step('rotate')])}
              >
                <Plus />
                Add step
              </button>
              <div className="row">
                <input
                  className="field"
                  placeholder="Workflow name"
                  value={recipe}
                  onChange={(e) => name(e.target.value)}
                />
                <button className="btn" onClick={saveRecipe}>
                  Save workflow
                </button>
              </div>
            </>
          )}
          <div className="row end">
            {tool.mode === 'convert' && (
              <button className="btn" onClick={() => choose(tool)}>
                <ArrowLeft />
                Formats
              </button>
            )}
            <button
              className="btn primary"
              disabled={!files.length}
              onClick={run}
            >
              {workflow ? (
                <>
                  <Play />
                  Run workflow
                </>
              ) : (
                <>
                  {current.mode === 'editor' ? 'Open editor' : current.title}
                  <ArrowRight />
                </>
              )}
            </button>
          </div>
        </div>
      )}
      {error && <p className="error">{error}</p>}
    </Modal>
  )
}
