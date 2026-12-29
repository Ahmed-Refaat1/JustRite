import { processFiles } from './api'
import { raster, toBlob, type PdfDoc } from './render'
export type Point = { x: number; y: number }
export type Mark = Point & {
  kind: string
  page: number
  w: number
  h: number
  color: string
  size: number
  text?: string
  image?: HTMLImageElement
  points?: Point[]
  mask?: { x: number; y: number; w: number; h: number }
}
export type PageItem = { page: number; rotate: number }
export function draw(ctx: CanvasRenderingContext2D, mark: Mark) {
  const { kind, x, y, w, h, color, size, text, image, points, mask } = mark
  ctx.save()
  ctx.fillStyle = color
  ctx.strokeStyle = color
  ctx.lineWidth = size
  ctx.lineJoin = 'round'
  ctx.lineCap = 'round'
  if (mask) {
    ctx.fillStyle = 'white'
    ctx.fillRect(mask.x, mask.y, mask.w, mask.h)
    ctx.fillStyle = color
  }
  if (points) {
    ctx.beginPath()
    ctx.moveTo(points[0].x, points[0].y)
    for (const p of points) ctx.lineTo(p.x, p.y)
    if (points.length === 1) ctx.lineTo(points[0].x + 0.1, points[0].y + 0.1)
    ctx.stroke()
  } else if (image) ctx.drawImage(image, x, y, w, h)
  else if (text !== undefined) {
    ctx.font = size + 'px Arial,sans-serif'
    ctx.textBaseline = 'top'
    text
      .split('\n')
      .forEach((line, i) => ctx.fillText(line, x, y + size * 1.22 * i))
  } else if (kind === 'rect') ctx.strokeRect(x, y, w, h)
  else if (kind === 'ellipse') {
    ctx.beginPath()
    ctx.ellipse(
      x + w / 2,
      y + h / 2,
      Math.abs(w) / 2,
      Math.abs(h) / 2,
      0,
      0,
      Math.PI * 2,
    )
    ctx.stroke()
  } else if (kind === 'line') {
    ctx.beginPath()
    ctx.moveTo(x, y)
    ctx.lineTo(x + w, y + h)
    ctx.stroke()
  } else {
    ctx.globalAlpha = kind === 'highlight' ? 0.38 : 1
    if (kind === 'redact') ctx.fillStyle = '#000'
    ctx.fillRect(x, y, w, h)
  }
  ctx.restore()
}
export function hit(mark: Mark, p: Point) {
  if (mark.points)
    return mark.points.some(
      (a) => Math.hypot(a.x - p.x, a.y - p.y) < 12 + mark.size,
    )
  return (
    p.x >= Math.min(mark.x, mark.x + mark.w) - 5 &&
    p.x <= Math.max(mark.x, mark.x + mark.w) + 5 &&
    p.y >= Math.min(mark.y, mark.y + mark.h) - 5 &&
    p.y <= Math.max(mark.y, mark.y + mark.h) + 5
  )
}
export function overlay(canvas: HTMLCanvasElement, marks: Mark[]) {
  const ctx = canvas.getContext('2d')!
  ctx.save()
  ctx.scale(canvas.width / 1000, canvas.width / 1000)
  marks.forEach((m) => draw(ctx, m))
  ctx.restore()
}
export async function produce(doc: PdfDoc, original: File, marks: Mark[]) {
  if (!marks.length) return original
  const flatten = marks.some((m) => m.kind === 'redact' || m.mask)
  const files: File[] = []
  const dimensions: number[][] = []
  const layers: Record<number, number> = {}
  for (let i = 1; i <= doc.numPages; i++) {
    const pageMarks = marks.filter((m) => m.page === i)
    if (!flatten && !pageMarks.length) continue
    const page = await doc.getPage(i)
    const viewport = page.getViewport({ scale: 1 })
    dimensions.push([viewport.width, viewport.height])
    const canvas = flatten
      ? await raster(page, 1700)
      : document.createElement('canvas')
    if (!flatten) {
      canvas.width = 1500
      canvas.height = Math.round((1500 * viewport.height) / viewport.width)
    }
    overlay(canvas, pageMarks)
    const blob = await toBlob(canvas, flatten ? 'image/jpeg' : 'image/png')
    layers[i] = files.length
    files.push(new File([blob], i + (flatten ? '.jpg' : '.png')))
  }
  return flatten
    ? processFiles(files, [{ op: 'images', options: { dimensions } }])
    : processFiles(
        [original, ...files],
        [{ op: 'annotate', options: { layers } }],
      )
}
export function loadImage(src: string) {
  return new Promise<HTMLImageElement>((resolve, reject) => {
    const img = new Image()
    img.onload = () => resolve(img)
    img.onerror = () => reject(new Error('Unable to load the image.'))
    img.src = src
  })
}
