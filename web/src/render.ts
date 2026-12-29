import {
  getDocument,
  GlobalWorkerOptions,
  type PDFDocumentProxy,
  type PDFPageProxy,
} from 'pdfjs-dist'
import worker from 'pdfjs-dist/build/pdf.worker.min.mjs?url'
GlobalWorkerOptions.workerSrc = worker
export type PdfDoc = PDFDocumentProxy
export function loadPdf(input: string | Uint8Array, password?: string) {
  const origin = location.origin
  return getDocument({
    ...(typeof input === 'string' ? { url: input } : { data: input }),
    password,
    cMapUrl: origin + '/cmaps/',
    cMapPacked: true,
    standardFontDataUrl: origin + '/standard_fonts/',
    wasmUrl: origin + '/wasm/',
    isEvalSupported: false,
  })
}
export async function raster(p: PDFPageProxy, width: number, rotation = 0) {
  const rot = (p.rotate + rotation + 360) % 360
  const natural = p.getViewport({ scale: 1, rotation: rot })
  const scale = Math.min(
    width / natural.width,
    Math.sqrt(24000000 / (natural.width * natural.height)),
  )
  const viewport = p.getViewport({ scale, rotation: rot })
  const canvas = document.createElement('canvas')
  canvas.width = Math.ceil(viewport.width)
  canvas.height = Math.ceil(viewport.height)
  await p.render({ canvas, viewport }).promise
  return canvas
}
export const toBlob = (canvas: HTMLCanvasElement, format = 'image/png') =>
  new Promise<Blob>((resolve, reject) =>
    canvas.toBlob(
      (b) =>
        b ? resolve(b) : reject(new Error('Could not export the canvas.')),
      format,
      0.94,
    ),
  )
