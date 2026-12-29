import { useEffect, useRef, useState, type ReactNode } from 'react'
import { X, LoaderCircle, ArrowLeft, Check, Presentation } from 'lucide-react'
import { createPortal } from 'react-dom'
import { go, report, update, type Entry } from './api'
export function Modal({
  title,
  children,
  close,
  wide = false,
}: {
  title: string
  close: () => void
  children: ReactNode
  wide?: boolean
}) {
  const ref = useRef<HTMLDialogElement>(null)
  useEffect(() => {
    const el = ref.current!
    el.showModal()
    return () => el.close()
  }, [])
  return createPortal(
    <dialog
      className={'modal ' + (wide ? 'wide' : '')}
      ref={ref}
      onCancel={(e) => {
        e.preventDefault()
        close()
      }}
      onClick={(e) => {
        if (e.target === e.currentTarget) close()
      }}
    >
      <div>
        <div className="row between">
          <h2>{title}</h2>
          <button className="icon-btn" aria-label="Close" onClick={close}>
            <X />
          </button>
        </div>
        {children}
      </div>
    </dialog>,
    document.body,
  )
}
export function Spinner({ label = 'Loading…' }: { label?: string }) {
  return (
    <div className="loading">
      <LoaderCircle className="spin" />
      {label}
    </div>
  )
}
export function FileIcon({ kind }: { kind: Entry['kind'] }) {
  return kind === 'board' ? (
    <span className="boardbadge">
      <Presentation size={19} />
    </span>
  ) : (
    <svg
      width="25"
      height="29"
      viewBox="0 0 25 29"
      fill="none"
      aria-label="PDF"
    >
      <path
        d="M5 1.4h10.5L23 9v16.3c0 1.2-.9 2.2-2.3 2.2H5c-1.3 0-2.2-1-2.2-2.2V3.6c0-1.2.9-2.2 2.2-2.2Z"
        fill="#FFF1F1"
        stroke="#F5474F"
        strokeWidth="1.7"
      />
      <path
        d="M15 2v6a1.5 1.5 0 0 0 1.5 1.5h6"
        stroke="#F5474F"
        strokeWidth="1.7"
        fill="#FDCCCF"
      />
      <rect y="13" width="22" height="10.7" rx="2.1" fill="#F04B50" />
      <text
        x="11"
        y="21"
        fill="white"
        textAnchor="middle"
        fontSize="8"
        fontWeight="800"
      >
        PDF
      </text>
    </svg>
  )
}
export function NameDialog({
  name,
  title,
  submit,
  close,
}: {
  name: string
  title: string
  submit: (s: string) => void
  close: () => void
}) {
  const [value, set] = useState(name)
  return (
    <Modal title={title} close={close}>
      <form
        onSubmit={(e) => {
          e.preventDefault()
          if (value.trim()) {
            submit(value.trim())
            close()
          }
        }}
      >
        <input
          className="field"
          aria-label="Name"
          autoFocus
          onFocus={(e) => e.target.select()}
          maxLength={120}
          required
          value={value}
          onChange={(e) => set(e.target.value)}
        />
        <div className="row end">
          <button type="button" className="btn" onClick={close}>
            Cancel
          </button>
          <button className="btn primary">Save</button>
        </div>
      </form>
    </Modal>
  )
}
export function EditorBar({
  file,
  status,
  children,
  back = () => go('home'),
}: {
  file: Entry
  status: string
  children: ReactNode
  back?: () => void
}) {
  const [name, setName] = useState(file.name)
  const [editing, setEditing] = useState(false)
  return (
    <header className="editor-bar row">
      <button
        className="icon-btn"
        aria-label="Back to workspace"
        onClick={back}
      >
        <ArrowLeft />
      </button>
      <img width="29" src="/logo.svg" alt="JustRite" />
      <span className="divider" />
      <button
        title="Rename"
        className="doc-name ellipsis"
        onClick={() => setEditing(true)}
      >
        {name}
      </button>
      {status && (
        <small className="save-status row">
          {status === 'Saved' && <Check size={15} />}
          {status}
        </small>
      )}
      <div className="row editor-actions">{children}</div>
      {editing && (
        <NameDialog
          title="Rename file"
          name={name}
          submit={(n) =>
            update(file.id, { name: n })
              .then((e) => setName(e.name))
              .catch(report)
          }
          close={() => setEditing(false)}
        />
      )}
    </header>
  )
}
