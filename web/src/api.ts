declare global {
  interface Window {
    __JUSTRITE_DESKTOP__?: boolean
    ipc?: { postMessage: (message: string) => void }
  }
}
export const desktop = !!window.__JUSTRITE_DESKTOP__

export interface Entry {
  id: string
  name: string
  kind: 'board' | 'pdf'
  rev: number
  modified: number
  size: number
  starred: boolean
  trashed: boolean
  template?: string
}
export type Options = Record<string, any>
export type Step = { op: string; options: Options }
export class ApiError extends Error {
  constructor(
    msg: string,
    public status: number,
  ) {
    super(msg)
  }
}
export async function request(path: string, init?: RequestInit) {
  const r = await fetch('/api/' + path, init)
  if (!r.ok) {
    const text = await r.text()
    let reason
    try {
      reason = JSON.parse(text).error
    } catch {}
    throw new ApiError(reason || text.slice(0, 160) || r.statusText, r.status)
  }
  return r
}
export async function list(): Promise<Entry[]> {
  return (await request('files')).json()
}
export async function create(
  name: string,
  kind: Entry['kind'],
  body: BodyInit,
): Promise<Entry> {
  return (
    await request('files?' + new URLSearchParams({ name, kind }), {
      method: 'POST',
      body,
    })
  ).json()
}
export async function update(
  id: string,
  changes: Partial<Entry>,
): Promise<Entry> {
  return (
    await request('files/' + id, {
      method: 'PATCH',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify(changes),
    })
  ).json()
}
export async function save(
  id: string,
  rev: number,
  body: BodyInit,
): Promise<Entry> {
  return (
    await request('files/' + id + '?rev=' + rev, { method: 'PUT', body })
  ).json()
}
export async function asFile(entry: Entry) {
  const r = await request('files/' + entry.id)
  return new File(
    [await r.blob()],
    entry.name + (entry.kind === 'board' ? '.excalidraw' : ''),
    { type: r.headers.get('Content-Type') || '' },
  )
}
export async function processFiles(
  files: File[],
  steps: Step[],
  batch = false,
) {
  const form = new FormData()
  for (const f of files) form.append('files', f)
  form.append('steps', JSON.stringify(steps))
  form.append('batch', String(batch))
  const r = await request('process', { method: 'POST', body: form })
  const name =
    r.headers.get('Content-Disposition')?.match(/filename="(.+)"/)?.[1] ||
    'JustRite.pdf'
  return new File([await r.blob()], name, {
    type: r.headers.get('Content-Type') || '',
  })
}
export function download(data: Blob, name: string) {
  const url = URL.createObjectURL(data)
  const link = document.createElement('a')
  link.href = url
  link.download = name
  link.click()
  setTimeout(() => URL.revokeObjectURL(url), 30000)
}
export const fileSize = (n: number) =>
  n >= 1048576
    ? (n / 1048576).toFixed(1) + ' MB'
    : Math.max(1, Math.round(n / 1024)) + ' KB'
export function relative(ms: number) {
  const mins = Math.max(0, Math.floor((Date.now() - ms) / 60000))
  if (mins < 1) return 'Just now'
  const [n, unit] =
    mins < 60
      ? [mins, 'minute']
      : mins < 1440
        ? [Math.floor(mins / 60), 'hour']
        : [Math.floor(mins / 1440), 'day']
  if (n > 14 && unit === 'day') return new Date(ms).toLocaleDateString()
  return n + ' ' + unit + (n === 1 ? '' : 's') + ' ago'
}
export function go(hash: string) {
  location.hash = hash
}
export const fileRoute = (f: Entry) => f.kind + '/' + f.id
export const profile = () => localStorage.getItem('jr-name') || 'Just Rite'
export const initials = () =>
  profile()
    .trim()
    .split(/\s+/)
    .slice(0, 2)
    .map((s) => s[0])
    .join('')
    .toUpperCase()
export const errorText = (e: unknown) =>
  e instanceof Error ? e.message : String(e)
export function notify(message: string) {
  window.dispatchEvent(new CustomEvent('jr-message', { detail: message }))
}
export function report(e: unknown) {
  notify(errorText(e))
}
export function local<T>(key: string, defaultValue: T): T {
  try {
    return JSON.parse(localStorage.getItem(key) ?? 'null') ?? defaultValue
  } catch {
    return defaultValue
  }
}
export function pick(accept: string, multiple = false) {
  return new Promise<File[]>((resolve) => {
    const input = document.createElement('input')
    input.type = 'file'
    input.accept = accept
    input.multiple = multiple
    input.onchange = () => resolve(Array.from(input.files || []))
    input.oncancel = () => resolve([])
    input.click()
  })
}
export async function newBoard(template?: string) {
  const title = template
    ? template.charAt(0).toUpperCase() + template.slice(1)
    : 'Untitled board'
  const f = await create(
    title,
    'board',
    JSON.stringify(template ? { template } : { elements: [] }),
  )
  go(fileRoute(f))
}
