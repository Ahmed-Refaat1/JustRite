import { defineConfig } from 'vite'
import react from '@vitejs/plugin-react'
import fs from 'node:fs'
const assets = [
  ['@excalidraw/excalidraw/dist/prod/fonts', 'fonts'],
  ['pdfjs-dist/standard_fonts', 'standard_fonts'],
  ['pdfjs-dist/cmaps', 'cmaps'],
  ['pdfjs-dist/wasm', 'wasm'],
]
for (const [from, to] of assets)
  fs.cpSync('node_modules/' + from, 'public/' + to, { recursive: true })
export default defineConfig({
  plugins: [react()],
  server: { proxy: { '/api': { target: 'http://127.0.0.1:3000', ws: true } } },
  build: { chunkSizeWarningLimit: 2300 },
})
