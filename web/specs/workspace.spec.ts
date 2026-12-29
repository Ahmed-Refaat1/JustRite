import { test, expect, type Page } from '@playwright/test'
import { execFileSync } from 'node:child_process'
import { readFile } from 'node:fs/promises'

async function openCopy(page: Page) {
  const files = await (await page.request.get('/api/files')).json()
  const src = files.find((f: any) => f.name === 'Quarterly report.pdf')
  const raw = await (await page.request.get('/api/files/' + src.id)).body()
  const item = await (
    await page.request.post('/api/files?kind=pdf&name=Test.pdf', { data: raw })
  ).json()
  await page.goto('/#pdf/' + item.id)
  await expect(page.locator('.annotation')).toBeVisible()
  return item.id
}
async function drag(page: Page, locator: string, from: number[], to: number[]) {
  await expect(page.locator(locator)).toBeVisible()
  const rect = (await page.locator(locator).boundingBox())!
  await page.mouse.move(rect.x + from[0], rect.y + from[1])
  await page.mouse.down()
  await page.mouse.move(rect.x + to[0], rect.y + to[1], { steps: 10 })
  await page.mouse.up()
}
async function download(page: Page, button: string) {
  const wait = page.waitForEvent('download')
  await page.getByTitle(button, { exact: true }).click()
  return (await wait).path()
}
test('workspace search, grid, list, document library, merge and download', async ({
  page,
}) => {
  await page.goto('/')
  await page.getByLabel('list view').click()
  await expect(page.locator('.files.list')).toBeVisible()
  await page.getByLabel('grid view').click()
  await page.keyboard.press('Control+k')
  await page.getByPlaceholder('Search files and tools').fill('Merge PDF')
  await page.getByRole('dialog').getByText('Merge PDF').click()
  for (const name of ['Quarterly report.pdf', 'Brand guidelines.pdf']) {
    await page.getByText('Choose from My files').click()
    await page.locator('.library-list').getByText(name).click()
  }
  await page
    .getByRole('dialog')
    .getByRole('button', { name: 'Merge PDF' })
    .click()
  const event = page.waitForEvent('download')
  await page.getByRole('button', { name: 'Download', exact: true }).click()
  const path = await (await event).path()
  expect(execFileSync('pdfinfo', [path]).toString()).toMatch(/Pages:\s+6/)
})
test('annotate, save, verify selectable text, reorder, redact and verify removal', async ({
  page,
}) => {
  const id = await openCopy(page)
  await page.getByTitle('Add text').click()
  await page.locator('.annotation').click({ position: { x: 300, y: 72 } })
  await page.locator('textarea').fill('Proof')
  await page.getByRole('button', { name: 'Apply' }).click()
  await expect(page.getByText('Unsaved edits')).toBeVisible()
  await page.getByTitle('Undo').click()
  await page.getByTitle('Redo').click()
  await page.getByTitle('Save edits').click()
  await expect(page.getByText('Saved', { exact: true })).toBeVisible()
  const saved = await (await page.request.get('/api/files/' + id)).body()
  expect(
    execFileSync('pdftotext', ['-', '-'], { input: saved }).toString(),
  ).toContain('Quarterly Report')
  expect(
    execFileSync('pdfimages', ['-list', '-'], { input: saved }).toString(),
  ).toContain('smask')
  await page.getByTitle('Organize pages').click()
  await page.getByTitle('Remove page').last().click()
  await page.getByText('Apply & save').click()
  await expect(page.getByText('1 / 2')).toBeVisible()
  await page.getByTitle('Redact', { exact: true }).click()
  await drag(page, '.annotation', [40, 115], [640, 200])
  await expect(page.getByText('Unsaved edits')).toBeVisible()
  const path = await download(page, 'Download PDF')
  expect(execFileSync('pdftotext', [path, '-']).toString().trim()).toBe('')
  expect(execFileSync('pdfinfo', [path]).toString()).toMatch(/Pages:\s+2/)
})
test('signature pad and editor search', async ({ page }) => {
  await openCopy(page)
  await page.getByTitle('Find text').click()
  await page.getByPlaceholder('Search document text').fill('Europe')
  await page.getByText(/Page 2 ·/).click()
  await expect(page.getByText('2 / 3')).toBeVisible()
  await page.getByTitle('Sign PDF').click()
  await drag(page, '.signature', [50, 50], [200, 80])
  await page.getByText('Add signature').click()
  await expect(page.locator('.selection')).toBeVisible()
  await expect(page.getByText('Unsaved edits')).toBeVisible()
})
test('board joins, sticky note sync, comments, export and reload', async ({
  page,
  context,
}) => {
  await page.goto('/')
  await page.getByText('New board', { exact: true }).click()
  await expect(page.getByTitle('Sticky note')).toBeVisible()
  const second = await context.newPage()
  await second.goto(page.url())
  await expect(second.locator('.live')).toHaveText('2')
  await page.getByTitle('Sticky note').click()
  await page.getByPlaceholder('Write your idea…').fill('Together')
  await page.getByText('Add sticky note').click()
  await expect(page.getByText('Saved', { exact: true })).toBeVisible()
  await page.getByTitle('Comments and votes').click()
  await page.getByPlaceholder('Add a comment').fill('Nice idea')
  await page.getByRole('button', { name: 'Comment', exact: true }).click()
  await expect(second.locator('.board-tools b')).toHaveText('1')
  await second.getByTitle('Export board').click()
  const waiter = second.waitForEvent('download')
  await second.getByText('Editable Excalidraw file').click()
  const file = await (await waiter).path()
  expect(await readFile(file, 'utf8')).toContain('Together')
  await second.reload()
  await expect(second.locator('.board-tools b')).toHaveText('1')
  await second.getByTitle('Comments and votes').click()
  await expect(second.getByText('Nice idea')).toBeVisible()
})
test('mobile home, board and editor fit the viewport', async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 })
  await page.goto('/')
  await expect(page.locator('.heroes')).toBeVisible()
  expect(
    await page.evaluate(() => document.documentElement.scrollWidth),
  ).toBeLessThanOrEqual(390)
  await page.getByText('New board', { exact: true }).click()
  await expect(page.locator('.board-surface')).toBeVisible()
  expect(
    await page.evaluate(() => document.documentElement.scrollWidth),
  ).toBeLessThanOrEqual(390)
  await openCopy(page)
  await expect(page.locator('.pdf-side')).not.toBeVisible()
  expect(
    await page.evaluate(() => document.documentElement.scrollWidth),
  ).toBeLessThanOrEqual(390)
})
test('PDF pages on the board and a board exported as PDF', async ({ page }) => {
  await page.goto('/')
  await page.getByText('New board', { exact: true }).click()
  await page.getByTitle('Insert PDF pages').click()
  await page
    .getByRole('dialog')
    .getByText('Quarterly report.pdf', { exact: true })
    .click()
  const id = page.url().split('/').at(-1)
  await expect
    .poll(
      async () => {
        const raw = await (await page.request.get('/api/files/' + id)).json()
        return raw.elements.filter((e) => e.type === 'image').length
      },
      { timeout: 24000 },
    )
    .toBe(3)
  await page.getByTitle('Export board').click()
  const wait = page.waitForEvent('download')
  await page.getByText('PDF document', { exact: true }).click()
  expect(
    execFileSync('pdfinfo', [await (await wait).path()]).toString(),
  ).toMatch(/Pages:\s+1/)
})
test('workspace file conflict protection, trash, restore, permanent deletion', async ({
  request,
}) => {
  const e = await (
    await request.post('/api/files?kind=board&name=Test', {
      data: { elements: [] },
    })
  ).json()
  const url = '/api/files/' + e.id
  const rev = url + '?rev=' + e.rev
  expect((await request.put(rev, { data: { elements: [] } })).ok()).toBe(true)
  expect((await request.put(rev, { data: { elements: [] } })).status()).toBe(
    409,
  )
  expect((await request.delete(url)).status()).toBe(400)
  for (const trashed of [true, false, true])
    expect(
      (await (await request.patch(url, { data: { trashed } })).json()).trashed,
    ).toBe(trashed)
  expect((await request.delete(url)).ok()).toBe(true)
  expect((await request.get(url)).status()).toBe(404)
})
