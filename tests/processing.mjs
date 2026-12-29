// End-to-end exercise of the processing API on a running, seeded test instance.
import assert from 'node:assert/strict'

const base = process.env.JUSTRITE_URL || 'http://127.0.0.1:3599'
const entries = await (await fetch(base + '/api/files')).json()
const files = await Promise.all(
  entries
    .filter(
      (e) =>
        e.kind === 'pdf' && /Quarterly report|Brand guidelines/.test(e.name),
    )
    .slice(-2)
    .map(
      async (e) =>
        new File(
          [await (await fetch(base + '/api/files/' + e.id)).blob()],
          e.name,
        ),
    ),
)
assert.equal(files.length, 2, 'Start a fresh instance with sample documents')
const [pdf] = files
async function run(op, options = {}, inputs = [pdf], batch = false) {
  const data = new FormData()
  for (const f of inputs) data.append('files', f)
  data.append(
    'steps',
    JSON.stringify(Array.isArray(op) ? op : [{ op, options }]),
  )
  data.append('batch', String(batch))
  const r = await fetch(base + '/api/process', { method: 'POST', body: data })
  if (!r.ok) throw Error(await r.text())
  const file = new File(
    [await r.blob()],
    r.headers.get('content-disposition').split('"')[1],
  )
  assert.ok(file.size > 0)
  const bytes = Buffer.from(await file.slice(0, 8).arrayBuffer())
  if (file.name.endsWith('.pdf'))
    assert.equal(bytes.subarray(0, 5).toString(), '%PDF-')
  if (/\.(pptx|docx|zip)$/.test(file.name))
    assert.equal(bytes.subarray(0, 2).toString(), 'PK')
  return file
}
let failures = 0
let checked = 0
async function test(label, fn) {
  try {
    await fn()
    checked++
    console.log('PASS', label)
  } catch (e) {
    failures++
    console.error('FAIL', label, e.message)
  }
}
for (const op of 'merge split splitSize tiles replaceColor accessibility rotate extract remove reorder reverse autoRotate removeBlanks layout booklet single bookmarks watermark stamp numbers crop scale overlay metadata attachments portfolio jpg png docx pptx csv text html archive compress optimize ocr repair linearize decompress gray invert contrast threshold scan raster rename permissions sanitize flatten unlockForms removeAnnotations removeImages removeSignatures compare info signatures fonts scripts structure check'.split(
  ' ',
)) {
  await test(op, async () => {
    const result = await run(
      op,
      {
        from: '#FFFFFF',
        to: '#FFFFEE',
        pages: op === 'remove' ? '1' : '1-2',
        text: op === 'bookmarks' ? '1 First\n2 Second' : 'Q3',
        password: 'Test-only',
        Title: 'JustRite sample',
      },
      ['merge', 'overlay', 'attachments', 'portfolio', 'compare'].includes(op)
        ? files
        : [pdf],
    )
    if (result.name.endsWith('.pdf')) await run('check', {}, [result])
  })
}
await test('encrypted round trip', async () => {
  const locked = await run('protect', { password: 'Test-only' })
  const unlocked = await run('unlock', { password: 'Test-only' }, [locked])
  await run('check', {}, [unlocked])
})
await test('images, extract and annotate', async () => {
  const f = await run('extract', { pages: '1' })
  const png = await run('png', { pixels: 800 }, [f])
  const im = await run('images', {}, [png])
  await run('extractImages', {}, [im])
  const edited = await run('annotate', { layers: { 1: 0 } }, [pdf, png])
  await run('check', {}, [edited])
})
await test('chapter split', async () => {
  const marked = await run('bookmarks', { text: '1 First\n2 Second' })
  await run('chapters', {}, [marked])
})
await test('organize', () =>
  run('organize', {
    order: [
      { page: 3, rotate: 90 },
      { page: 1, rotate: 0 },
    ],
  }))
await test('office', () =>
  run('office', {}, [new File(['Operating plan'], 'plan.txt')]))
await test('markdown', () =>
  run('markdown', {}, [new File(['# Operating plan'], 'plan.md')]))
await test('batch pipelines', () =>
  run(
    [{ op: 'rotate', options: { angle: 90 } }, { op: 'numbers' }],
    {},
    files,
    true,
  ))
await test('invalid ranges', () =>
  assert.rejects(run('remove', { pages: '1-z' })))
console.log({ checked, failures })
process.exitCode = Number(failures > 0)
