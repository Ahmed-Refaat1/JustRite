# HTTP API

Use the same host and access controls as the web interface. All requests below are relative to the server root. With a configured password, authenticate as `justrite` using HTTP Basic over TLS.

## Process documents

Send multipart form data to `POST /api/process`. Repeat the `files` field in input order. Put an ordered JSON array in `steps`. The first operation receives all inputs. Subsequent steps receive the preceding result. Set the optional field `batch=true` to run the sequence independently on each file. A single result is returned as a file. Multiple batch results are zipped.

```sh
curl --fail-with-body http://127.0.0.1:3000/api/process \
  -F 'files=@first.pdf' -F 'files=@second.pdf' \
  -F 'steps=[{"op":"merge"},{"op":"numbers","options":{"start":1}},{"op":"optimize"}]' \
  --output combined.pdf
```

```sh
curl --fail-with-body http://127.0.0.1:3000/api/process \
  -F 'files=@combined.pdf' \
  -F 'steps=[{"op":"extract","options":{"pages":"1,3-5,z"}}]' \
  --output selection.pdf
```

Page numbers start at 1. Use `z` for the final page, or `odd` and `even` to select alternating pages. Keep non-PDF outputs as the last step. Requests support up to 128 MiB, 256 input files, 16 steps, and four simultaneous processing jobs. External programs have a 100-second timeout per invocation. The processor applies a 256 MiB result limit. Large raster jobs can still require significant memory and temporary storage.

## Workspace

| Request | Purpose |
| --- | --- |
| `GET /api/health` | Plain text readiness response |
| `GET /api/files` | List file metadata including trash, sorted by modification time |
| `POST /api/files?kind=pdf&name=Sample.pdf` | Send raw PDF bytes and receive the new entry |
| `POST /api/files?kind=board&name=Plan` | Send a JSON scene, initially `{"elements":[]}` |
| `GET /api/files/{id}` | Read PDF bytes or board JSON. The X-Revision header carries the file revision. |
| `PUT /api/files/{id}?rev=2` | Save the next revision. A stale write returns HTTP 409. |
| `PATCH /api/files/{id}` | Send JSON with any of `name`, `starred`, `trashed` |
| `DELETE /api/files/{id}` | Permanently delete a previously trashed file |
| `GET /api/files/{id}/thumbnail` | Read a previously saved board thumbnail |
| `PUT /api/files/{id}/thumbnail?rev=2` | Save a PNG thumbnail for the current revision |
| `WS /api/live/{id}` | Receive revision notices and exchange transient cursor, reaction and timer events |

The browser reconciles remote board elements with the current scene after a revision notice. Persistent content goes through the revision-checked PUT route. When a board needs a merge, the client reloads its latest scene before retrying.

## Processing index

These are processing operation names. Options are JSON properties inside `options`. The browser handles text editing, selection, signing by hand, form placement and redaction before submitting page overlays or flattened page images. `organize` takes an `order` array of objects such as `{"page":2,"rotate":90}`. `annotate` takes the base PDF followed by transparent PNGs and a `layers` object mapping one-based page numbers to zero-based PNG indexes.

### Organize

| Operation | Purpose | Options and examples |
| --- | --- | --- |
| `merge` | Combine several documents in your chosen order. | — |
| `split` | Save each group of pages as a PDF in a ZIP file. | `count` = 1 |
| `chapters` | Create a PDF for each top-level chapter. | — |
| `splitSize` | Split into parts that fit a size limit. | `kb` = 1024 |
| `tiles` | Separate each page into a grid of image-only pages. | `columns` = 2, `rows` = 1 |
| `rotate` | Turn all pages or a selection clockwise. | `angle` (90, 180, 270), `pages` |
| `extract` | Keep a range, odd or even pages. | `pages` = "1-2, 3" |
| `remove` | Delete specific pages or ranges. | `pages` = "1-2, 3" |
| `reorder` | List pages in any order, including duplicates. | `pages` = "2, 1, 3-z" |
| `reverse` | Put the last page first. | — |
| `autoRotate` | Detect text orientation using Tesseract. | — |
| `removeBlanks` | Discard pages with almost no visible marks. | — |
| `layout` | Arrange pages on a print sheet. | `count` (2, 4, 6, 9) |
| `booklet` | Pair pages in booklet printing order. | — |
| `single` | Stack pages into a single vertical sheet. | — |
| `bookmarks` | Replace the outline with one page number and title per line. | `text` = "1 Introduction" |

### Edit

| Operation | Purpose | Options and examples |
| --- | --- | --- |
| `watermark` | Add diagonal text across every page. | `text` = "CONFIDENTIAL", `opacity` = 25 |
| `stamp` | Stamp the top right of each page. | `text` = "APPROVED" |
| `numbers` | Use {n} for page number and {total} for page count. | `text` = "Page {n} of {total}", `start` = 1 |
| `crop` | Adjust the visible margins. Cropped content stays in the file. | `margin` = 18 |
| `scale` | Resize page contents around their center. | `scale` = 85 |
| `overlay` | Layer a second PDF over the first. | — |
| `metadata` | Replace document properties. Blank fields are cleared. | `Title`, `Author`, `Subject`, `Keywords` |
| `attachments` | Attach files to the first PDF. | — |
| `portfolio` | Create a collection from a cover PDF and attachments. | — |

### Convert

| Operation | Purpose | Options and examples |
| --- | --- | --- |
| `images` | Combine JPG, PNG, TIFF, GIF, BMP or WebP images. | `size` (original, a4, letter) |
| `office` | Convert Word, Excel, PowerPoint, OpenDocument or text files. | — |
| `markdown` | Typeset a Markdown document. | — |
| `jpg` | Export each page as an image. | `pixels` = 1800 |
| `png` | Export each page as an image. | `pixels` = 1800 |
| `docx` | Convert pages to a DOCX file with LibreOffice. | — |
| `pptx` | Place each page as an image on its own slide. | — |
| `csv` | Estimate table columns from text spacing. | — |
| `text` | Read selectable text in layout order. | — |
| `html` | Package web pages and images as a ZIP. | — |
| `extractImages` | Export embedded images to a ZIP archive. | — |
| `archive` | Rewrite with Ghostscript PDF/A-2 settings. Validate before archiving. | — |

### Optimize

| Operation | Purpose | Options and examples |
| --- | --- | --- |
| `compress` | Reduce image sizes to create a smaller file. | `quality` (low, medium, high) |
| `optimize` | Recompress streams without changing image resolution. | — |
| `ocr` | Recognize text in scans to make them searchable. | `language` = "eng" |
| `repair` | Rebuild damaged PDFs with Ghostscript. | — |
| `linearize` | Optimize page loading for the web. | — |
| `decompress` | Unpack compressed content streams. | — |
| `gray` | Convert colors to shades of gray. | — |
| `invert` | Invert each rendered page. | — |
| `replaceColor` | Swap a color in an image-only copy. | `from` = "#ffffff", `to` = "#fff3d1", `tolerance` = 12 |
| `contrast` | Increase contrast on rendered pages. | `contrast` = 25 |
| `threshold` | Convert scans into two-tone images. | `level` = 160 |
| `scan` | Create a softened monochrome copy. | — |
| `raster` | Render each page as a flat image. | — |
| `rename` | Name the output using its first line of text. | — |

### Protect

| Operation | Purpose | Options and examples |
| --- | --- | --- |
| `certSign` | Choose a PDF, then a PKCS #12 identity. The server receives your key and password. Only use a trusted server over HTTPS or localhost. | `password`, `reason` = "Approved" |
| `protect` | Require a password to open this PDF. | `password` |
| `unlock` | Remove password protection using the current password. | `password` |
| `permissions` | Restrict editing and copying in readers that honor permissions. | `password`, `print` (yes, no) |
| `sanitize` | Remove common script, attachment, form and metadata entries. | — |
| `flatten` | Merge form and annotation appearances into pages. | — |
| `unlockForms` | Clear read-only flags on form fields. | — |
| `removeAnnotations` | Remove comments, widgets and links. | — |
| `removeImages` | Remove embedded image objects. | — |
| `removeSignatures` | Clear signature field values and appearances. | — |

### Inspect

| Operation | Purpose | Options and examples |
| --- | --- | --- |
| `compare` | View a line-by-line text comparison. | — |
| `info` | View properties, page boxes and file details. | — |
| `signatures` | Inspect digital signatures using pdfsig. | — |
| `fonts` | Inspect embedded fonts and encodings. | — |
| `scripts` | Display embedded scripts as plain text. | — |
| `accessibility` | Check tagging, language, title, outline and figure descriptions. | — |
| `structure` | Read the accessibility structure tree. | — |
| `check` | Check for structural and stream errors. | — |
