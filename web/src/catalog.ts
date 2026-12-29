import * as I from 'lucide-react'
import type { Options } from './api'
export type Field = {
  key: string
  label: string
  value: string | number
  choices?: string[]
  kind?: string
}
const field = (
  key: string,
  label: string,
  value: string | number = '',
  choices?: string[],
  kind?: string,
): Field => ({ key, label, value, choices, kind })
export type Tool = {
  op: string
  title: string
  description: string
  icon: I.LucideIcon
  color: string
  category: string
  fields: Field[]
  mode?: 'editor' | 'convert' | 'workflow'
  accept?: string
  multi?: boolean
  output?: string
}
export const categories = [
  'Organize',
  'Edit',
  'Convert',
  'Optimize',
  'Protect',
  'Inspect',
  'Automate',
]
export const catalog: Tool[] = []
let category = categories[0]
const add = (
  op: string,
  title: string,
  description: string,
  icon: I.LucideIcon,
  color: string,
  fields: Field[] = [],
  extra: Partial<Tool> = {},
) =>
  catalog.push({
    op,
    title,
    description,
    icon,
    color,
    fields,
    category,
    ...extra,
  })
const pages = field('pages', 'Pages or ranges', '1-2, 3')
const pass = field('password', 'Password', '', undefined, 'password')
const multi = { multi: true }
const text = { output: 'txt' }
const edit = { mode: 'editor' as const }
add(
  'merge',
  'Merge PDF',
  'Combine several documents in your chosen order.',
  I.Merge,
  'blue',
  [],
  multi,
)
add(
  'split',
  'Split PDF',
  'Save each group of pages as a PDF in a ZIP file.',
  I.Scissors,
  'orange',
  [field('count', 'Pages per file', 1)],
  { output: 'zip' },
)
add(
  'chapters',
  'Split by bookmarks',
  'Create a PDF for each top-level chapter.',
  I.BookOpen,
  'blue',
  [],
  { output: 'zip' },
)
add(
  'splitSize',
  'Split by size',
  'Split into parts that fit a size limit.',
  I.Files,
  'teal',
  [field('kb', 'Maximum KB per file', 1024)],
  { output: 'zip' },
)
add(
  'tiles',
  'Split scans',
  'Separate each page into a grid of image-only pages.',
  I.Grid3X3,
  'purple',
  [field('columns', 'Columns', 2), field('rows', 'Rows', 1)],
)
add(
  'organize',
  'Organize PDF',
  'Drag, rotate, duplicate and delete pages.',
  I.LayoutGrid,
  'teal',
  [],
  edit,
)
add(
  'rotate',
  'Rotate PDF',
  'Turn all pages or a selection clockwise.',
  I.RotateCw,
  'blue',
  [
    field('angle', 'Degrees', 90, ['90', '180', '270']),
    field('pages', 'Pages (blank for all)'),
  ],
)
add(
  'extract',
  'Extract pages',
  'Keep a range, odd or even pages.',
  I.FileOutput,
  'purple',
  [pages],
)
add(
  'remove',
  'Remove pages',
  'Delete specific pages or ranges.',
  I.FileMinus2,
  'pink',
  [pages],
)
add(
  'reorder',
  'Reorder pages',
  'List pages in any order, including duplicates.',
  I.ListOrdered,
  'teal',
  [field('pages', 'Page sequence', '2, 1, 3-z')],
)
add(
  'reverse',
  'Reverse PDF',
  'Put the last page first.',
  I.ArrowDownUp,
  'orange',
)
add(
  'autoRotate',
  'Auto rotate',
  'Detect text orientation using Tesseract.',
  I.RotateCcw,
  'blue',
)
add(
  'removeBlanks',
  'Remove blank pages',
  'Discard pages with almost no visible marks.',
  I.FileX2,
  'green',
)
add(
  'layout',
  'Multiple pages per sheet',
  'Arrange pages on a print sheet.',
  I.Grid2X2,
  'blue',
  [field('count', 'Pages per sheet', 4, ['2', '4', '6', '9'])],
)
add(
  'booklet',
  'Booklet',
  'Pair pages in booklet printing order.',
  I.BookOpen,
  'purple',
)
add(
  'single',
  'One long page',
  'Stack pages into a single vertical sheet.',
  I.ScrollText,
  'orange',
)
add(
  'bookmarks',
  'Edit bookmarks',
  'Replace the outline with one page number and title per line.',
  I.Bookmark,
  'pink',
  [field('text', 'Bookmarks', '1 Introduction', undefined, 'textarea')],
)
category = categories[1]
add(
  'edit',
  'Edit PDF',
  'Add or replace text, images, drawings and shapes.',
  I.SquarePen,
  'blue',
  [],
  edit,
)
add(
  'sign',
  'Sign PDF',
  'Place a drawn signature on the document.',
  I.Signature,
  'pink',
  [],
  edit,
)
add(
  'highlight',
  'Annotate',
  'Highlight passages and mark up pages.',
  I.Highlighter,
  'orange',
  [],
  edit,
)
add(
  'form',
  'Fill forms',
  'Enter text and place marks on a form.',
  I.ListChecks,
  'green',
  [],
  edit,
)
add(
  'image',
  'Add image',
  'Place an image on a PDF page.',
  I.ImagePlus,
  'teal',
  [],
  edit,
)
add(
  'watermark',
  'Watermark',
  'Add diagonal text across every page.',
  I.Droplets,
  'blue',
  [field('text', 'Text', 'CONFIDENTIAL'), field('opacity', 'Opacity (%)', 25)],
)
add(
  'stamp',
  'Add stamp',
  'Stamp the top right of each page.',
  I.Stamp,
  'pink',
  [field('text', 'Stamp text', 'APPROVED')],
)
add(
  'numbers',
  'Page numbers',
  'Use {n} for page number and {total} for page count.',
  I.ListOrdered,
  'purple',
  [
    field('text', 'Format', 'Page {n} of {total}'),
    field('start', 'Start at', 1),
  ],
)
add(
  'crop',
  'Crop PDF',
  'Adjust the visible margins. Cropped content stays in the file.',
  I.Crop,
  'teal',
  [field('margin', 'Trim each side (points)', 18)],
)
add(
  'scale',
  'Scale content',
  'Resize page contents around their center.',
  I.Scaling,
  'blue',
  [field('scale', 'Scale (%)', 85)],
)
add(
  'overlay',
  'Overlay PDFs',
  'Layer a second PDF over the first.',
  I.Layers,
  'purple',
  [],
  multi,
)
add(
  'metadata',
  'Edit metadata',
  'Replace document properties. Blank fields are cleared.',
  I.Tags,
  'orange',
  ['Title', 'Author', 'Subject', 'Keywords'].map((k) => field(k, k)),
)
add(
  'attachments',
  'Add attachments',
  'Attach files to the first PDF.',
  I.Paperclip,
  'blue',
  [],
  { ...multi, accept: '*' },
)
add(
  'portfolio',
  'PDF portfolio',
  'Create a collection from a cover PDF and attachments.',
  I.FolderPlus,
  'teal',
  [],
  { ...multi, accept: '*' },
)
category = categories[2]
add(
  'convert',
  'Convert PDF',
  'Choose a conversion format.',
  I.ArrowLeftRight,
  'purple',
  [],
  { mode: 'convert' },
)
add(
  'images',
  'Images to PDF',
  'Combine JPG, PNG, TIFF, GIF, BMP or WebP images.',
  I.Images,
  'teal',
  [field('size', 'Page size', 'original', ['original', 'a4', 'letter'])],
  { ...multi, accept: '.jpg,.jpeg,.png,.webp,.bmp,.tiff,.tif,.gif' },
)
add(
  'office',
  'Office to PDF',
  'Convert Word, Excel, PowerPoint, OpenDocument or text files.',
  I.FileInput,
  'blue',
  [],
  { accept: '.doc,.docx,.xls,.xlsx,.ppt,.pptx,.odt,.odp,.ods,.rtf,.txt,.csv' },
)
add(
  'markdown',
  'Markdown to PDF',
  'Typeset a Markdown document.',
  I.FileCode2,
  'purple',
  [],
  { accept: '.md,.markdown' },
)
for (const format of ['jpg', 'png'])
  add(
    format,
    'PDF to ' + format.toUpperCase(),
    'Export each page as an image.',
    I.Image,
    'orange',
    [field('pixels', 'Long edge (pixels)', 1800)],
    { output: format },
  )
add(
  'docx',
  'PDF to Word',
  'Convert pages to a DOCX file with LibreOffice.',
  I.FileType,
  'blue',
  [],
  { output: 'docx' },
)
add(
  'pptx',
  'PDF to PowerPoint',
  'Place each page as an image on its own slide.',
  I.Presentation,
  'orange',
  [],
  { output: 'pptx' },
)
add(
  'csv',
  'PDF to CSV',
  'Estimate table columns from text spacing.',
  I.Table,
  'green',
  [],
  { output: 'csv' },
)
add(
  'text',
  'PDF to text',
  'Read selectable text in layout order.',
  I.Text,
  'blue',
  [],
  text,
)
add(
  'html',
  'PDF to HTML',
  'Package web pages and images as a ZIP.',
  I.CodeXml,
  'purple',
  [],
  { output: 'zip' },
)
add(
  'extractImages',
  'Extract images',
  'Export embedded images to a ZIP archive.',
  I.Images,
  'green',
  [],
  { output: 'zip' },
)
add(
  'archive',
  'Archive PDF',
  'Rewrite with Ghostscript PDF/A-2 settings. Validate before archiving.',
  I.Archive,
  'pink',
)
category = categories[3]
add(
  'compress',
  'Compress PDF',
  'Reduce image sizes to create a smaller file.',
  I.Shrink,
  'green',
  [field('quality', 'Output quality', 'medium', ['low', 'medium', 'high'])],
)
add(
  'optimize',
  'Lossless compression',
  'Recompress streams without changing image resolution.',
  I.FoldVertical,
  'teal',
)
add(
  'ocr',
  'OCR PDF',
  'Recognize text in scans to make them searchable.',
  I.ScanText,
  'purple',
  [field('language', 'Tesseract language code', 'eng')],
)
add(
  'repair',
  'Repair PDF',
  'Rebuild damaged PDFs with Ghostscript.',
  I.Wrench,
  'orange',
)
add(
  'linearize',
  'Fast web view',
  'Optimize page loading for the web.',
  I.Globe,
  'blue',
)
add(
  'decompress',
  'Decompress PDF',
  'Unpack compressed content streams.',
  I.Expand,
  'teal',
)
add(
  'gray',
  'Grayscale',
  'Convert colors to shades of gray.',
  I.SwatchBook,
  'gray',
)
add(
  'invert',
  'Invert colors',
  'Invert each rendered page.',
  I.Contrast,
  'purple',
)
add(
  'replaceColor',
  'Replace color',
  'Swap a color in an image-only copy.',
  I.Palette,
  'pink',
  [
    field('from', 'Find color', '#ffffff', undefined, 'color'),
    field('to', 'Replace with', '#fff3d1', undefined, 'color'),
    field('tolerance', 'Channel tolerance (0–255)', 12),
  ],
)
add(
  'contrast',
  'Adjust contrast',
  'Increase contrast on rendered pages.',
  I.SunMedium,
  'orange',
  [field('contrast', 'Contrast increase (%)', 25)],
)
add(
  'threshold',
  'Black and white',
  'Convert scans into two-tone images.',
  I.CircleDashed,
  'gray',
  [field('level', 'Threshold (0–255)', 160)],
)
add(
  'scan',
  'Scanner effect',
  'Create a softened monochrome copy.',
  I.Scan,
  'blue',
)
add(
  'raster',
  'Rasterize PDF',
  'Render each page as a flat image.',
  I.ScanLine,
  'green',
)
add(
  'rename',
  'Auto rename',
  'Name the output using its first line of text.',
  I.TextCursorInput,
  'pink',
)
category = categories[4]
add(
  'certSign',
  'Certificate signature',
  'Choose a PDF, then a PKCS #12 identity. The server receives your key and password. Only use a trusted server over HTTPS or localhost.',
  I.FileKey,
  'purple',
  [
    { ...pass, label: 'Certificate password' },
    field('reason', 'Reason', 'Approved'),
  ],
  { multi: true, accept: '.pdf,.p12,.pfx' },
)
add(
  'protect',
  'Protect PDF',
  'Require a password to open this PDF.',
  I.LockKeyhole,
  'orange',
  [pass],
)
add(
  'unlock',
  'Unlock PDF',
  'Remove password protection using the current password.',
  I.LockKeyholeOpen,
  'green',
  [pass],
)
add(
  'permissions',
  'Set permissions',
  'Restrict editing and copying in readers that honor permissions.',
  I.ShieldCheck,
  'blue',
  [
    { ...pass, label: 'Owner password' },
    field('print', 'Allow printing', 'yes', ['yes', 'no']),
  ],
)
add(
  'redact',
  'Redact PDF',
  'Permanently obscure selected areas in a flattened copy.',
  I.EyeOff,
  'pink',
  [],
  edit,
)
add(
  'sanitize',
  'Sanitize PDF',
  'Remove common script, attachment, form and metadata entries.',
  I.Shield,
  'teal',
)
add(
  'flatten',
  'Flatten PDF',
  'Merge form and annotation appearances into pages.',
  I.Layers2,
  'purple',
)
add(
  'unlockForms',
  'Enable form editing',
  'Clear read-only flags on form fields.',
  I.TextCursor,
  'green',
)
add(
  'removeAnnotations',
  'Remove annotations',
  'Remove comments, widgets and links.',
  I.Eraser,
  'orange',
)
add(
  'removeImages',
  'Remove images',
  'Remove embedded image objects.',
  I.ImageOff,
  'blue',
)
add(
  'removeSignatures',
  'Remove signatures',
  'Clear signature field values and appearances.',
  I.Signature,
  'pink',
)
category = categories[5]
add(
  'compare',
  'Compare PDFs',
  'View a line-by-line text comparison.',
  I.Columns2,
  'blue',
  [],
  { ...multi, ...text },
)
add(
  'info',
  'PDF information',
  'View properties, page boxes and file details.',
  I.Info,
  'purple',
  [],
  text,
)
add(
  'signatures',
  'Check signatures',
  'Inspect digital signatures using pdfsig.',
  I.BadgeCheck,
  'teal',
  [],
  text,
)
add(
  'fonts',
  'List fonts',
  'Inspect embedded fonts and encodings.',
  I.Type,
  'orange',
  [],
  text,
)
add(
  'scripts',
  'Inspect JavaScript',
  'Display embedded scripts as plain text.',
  I.Braces,
  'green',
  [],
  text,
)
add(
  'accessibility',
  'Accessibility review',
  'Check tagging, language, title, outline and figure descriptions.',
  I.Accessibility,
  'teal',
  [],
  text,
)
add(
  'structure',
  'Inspect tags',
  'Read the accessibility structure tree.',
  I.Network,
  'blue',
  [],
  text,
)
add(
  'check',
  'Validate PDF',
  'Check for structural and stream errors.',
  I.FileCheck,
  'green',
  [],
  text,
)
category = categories[6]
add(
  'workflow',
  'Create workflow',
  'Chain and save repeatable processing steps.',
  I.Workflow,
  'purple',
  [],
  { mode: 'workflow' },
)
export const findTool = (op: string) => catalog.find((t) => t.op === op)!
export const defaults = (t: Tool): Options =>
  Object.fromEntries(t.fields.map((f) => [f.key, f.value]))
export const quick = [
  'merge',
  'split',
  'compress',
  'convert',
  'edit',
  'sign',
  'organize',
  'protect',
].map(findTool)
