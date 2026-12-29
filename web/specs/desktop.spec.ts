import { test, expect } from '@playwright/test'
import { readFile } from 'node:fs/promises'

// Exercise the webview UI and file round trip in a browser. Windows dialogs
// themselves are outside this test and require a Windows smoke test.
test('desktop opens PDFs, creates boards and saves editable local copies', async ({
  page,
}) => {
  await page.addInitScript(() => {
    Object.defineProperty(window, '__JUSTRITE_DESKTOP__', { value: true })
    window.ipc = {
      postMessage: (message) =>
        document.documentElement.setAttribute('data-bridge', message),
    }
  })
  await page.goto('/')
  await expect(page.locator('html')).toHaveAttribute('data-bridge', 'ready')
  await expect(page.getByRole('button', { name: 'Open PDF' })).toBeVisible()
  const files = await (await page.request.get('/api/files')).json()
  const file = files.find((f: any) => f.name === 'Quarterly report.pdf')
  const buffer = await (await page.request.get('/api/files/' + file.id)).body()
  const chooser = page.waitForEvent('filechooser')
  await page.keyboard.press('Control+o')
  await (await chooser).setFiles({
    name: 'Desktop test.pdf',
    mimeType: 'application/pdf',
    buffer,
  })
  await expect(page.getByTitle('Save PDF as…')).toBeVisible()
  const pdf = page.waitForEvent('download')
  await page.getByTitle('Save PDF as…').click()
  expect((await pdf).suggestedFilename()).toBe('Desktop test.pdf')
  await page.keyboard.press('Control+n')
  await expect(page.getByTitle('Sticky note')).toBeVisible()
  await expect(page.getByTitle('Share board')).toHaveCount(0)
  await page.getByTitle('Sticky note').click()
  await page.getByPlaceholder('Write your idea…').fill('Desktop check')
  await page.getByText('Add sticky note').click()
  await expect(page.getByText('Saved', { exact: true })).toBeVisible()
  const board = page.waitForEvent('download')
  await page.getByText('Save a copy', { exact: true }).click()
  const item = await board
  expect(item.suggestedFilename()).toMatch(/\.justrite$/)
  const scene = JSON.parse(await readFile(await item.path(), 'utf8'))
  expect(scene.elements.some((e: any) => e.text === 'Desktop check')).toBe(true)
})
