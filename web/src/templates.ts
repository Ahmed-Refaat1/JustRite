import { convertToExcalidrawElements as convert } from '@excalidraw/excalidraw'
type Shape = NonNullable<Parameters<typeof convert>[0]>[number]
export const paper = [
  '#ffe48a',
  '#ffb9cf',
  '#b0efda',
  '#cdbbff',
  '#a5d8ff',
  '#ffc9a9',
]
const ink = '#25304b'
function rect(
  x: number,
  y: number,
  width: number,
  height: number,
  color = 'transparent',
  stroke = ink,
): Shape {
  return {
    type: 'rectangle',
    x,
    y,
    width,
    height,
    backgroundColor: color,
    strokeColor: stroke,
    fillStyle: 'solid',
    strokeWidth: 2,
    roughness: 1,
  }
}
function line(
  x: number,
  y: number,
  w: number,
  h: number,
  arrow = false,
): Shape {
  return {
    type: arrow ? 'arrow' : 'line',
    x,
    y,
    strokeColor: ink,
    points: [
      [0, 0],
      [w, h],
    ],
    strokeWidth: 2,
    roughness: 1,
  }
}
function note(
  x: number,
  y: number,
  text: string,
  backgroundColor: string,
  angle = 0,
): Shape {
  return {
    type: 'rectangle',
    x,
    y,
    width: 165,
    height: 145,
    fillStyle: 'solid',
    strokeColor: 'transparent',
    backgroundColor,
    roughness: 0,
    angle,
    label: { text, fontFamily: 5, fontSize: 21, strokeColor: ink },
  }
}
export function sticky(x: number, y: number, text: string, color: string) {
  return convert([note(x - 82, y - 72, text, color)])
}
export function template(name: string, x = 0, y = 0) {
  const shapes: Shape[] = []
  if (name === 'brainstorm') {
    shapes.push(
      {
        type: 'ellipse',
        x: 280,
        y: 180,
        width: 280,
        height: 154,
        fillStyle: 'solid',
        strokeColor: '#285be0',
        backgroundColor: '#e7efff',
        label: {
          text: 'Big idea',
          fontSize: 44,
          fontFamily: 5,
          strokeColor: ink,
        },
      },
      note(30, 22, 'Who is it for?', paper[0], -0.13),
      note(652, 17, 'What will we build?', paper[2], 0.1),
      note(26, 344, 'What could go wrong?', paper[1], 0.12),
      note(659, 338, 'Next steps', paper[3], -0.09),
      line(295, 218, -83, -65, true),
      line(543, 212, 90, -68, true),
      line(300, 310, -88, 68, true),
      line(547, 309, 91, 69, true),
    )
  } else if (name === 'wireframe') {
    for (let i = 0; i < 3; i++) {
      const a = 300 * i
      shapes.push(
        rect(a, 0, 190, 370, '#fff'),
        line(a + 68, 16, 54, 0),
        line(a + 20, 42, 28, 0),
        line(a + 20, 48, 28, 0),
        rect(a + 22, 303, 145, 36, i === 1 ? paper[3] : paper[4]),
      )
      if (i === 0)
        shapes.push(
          rect(a + 22, 76, 145, 100, '#d0e4ff'),
          line(a + 22, 76, 145, 100),
          line(a + 167, 76, -145, 100),
          line(a + 22, 208, 133, 0),
          line(a + 22, 232, 90, 0),
          line(a + 22, 256, 130, 0),
        )
      else if (i === 1) {
        for (let j = 0; j < 3; j++)
          shapes.push(
            rect(a + 24, 80 + j * 70, 50, 48, '#e6dbff'),
            line(a + 88, 95 + j * 70, 74, 0),
            line(a + 88, 115 + j * 70, 58, 0),
          )
      } else
        shapes.push(
          {
            type: 'ellipse',
            x: a + 45,
            y: 99,
            width: 100,
            height: 100,
            backgroundColor: paper[2],
            strokeColor: ink,
            fillStyle: 'solid',
          },
          line(a + 70, 150, 20, 18),
          line(a + 90, 168, 34, -44),
          line(a + 48, 235, 98, 0),
          line(a + 64, 255, 65, 0),
        )
      if (i < 2) shapes.push(line(a + 210, 165, 70, 0, true))
    }
  } else {
    const headings =
      name === 'retro'
        ? ['Went well', 'Could improve', 'Action items']
        : ['To do', 'In progress', 'Done']
    headings.forEach((text, i) => {
      const a = i * 275
      shapes.push(
        {
          type: 'text',
          text,
          x: a + 20,
          y: 20,
          fontFamily: 5,
          fontSize: 29,
          strokeColor: ink,
        },
        rect(a, 70, 250, 505, '#f7f8fc', '#d2d7e3'),
        note(a + 41, 109, 'Add an idea', paper[[0, 3, 2][i]]),
        note(a + 41, 295, 'Double-click to edit', paper[[0, 3, 2][i]]),
      )
    })
  }
  return convert(
    shapes.map(
      (s) => ({ ...s, x: (s.x || 0) + x, y: (s.y || 0) + y }) as Shape,
    ),
  )
}
