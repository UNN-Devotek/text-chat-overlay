import { Resvg } from '@resvg/resvg-js'
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs'
import { Buffer } from 'node:buffer'

for (const channel of ['dev', 'prod']) {
  const dir = `src-tauri/icons/${channel}`
  mkdirSync(dir, { recursive: true })
  const sizes = [16, 24, 32, 48, 64, 256]
  const header = Buffer.alloc(6 + sizes.length * 16)
  header.writeUInt16LE(1, 2)
  header.writeUInt16LE(sizes.length, 4)
  let offset = header.length
  const images = sizes.map((size, index) => {
    const suffix = (channel === 'dev' ? '-dev' : '') + (size < 48 ? '-small' : '')
    const svg = readFileSync(`assets/icon/text-chat-overlay${suffix}.svg`)
    const png = new Resvg(svg, { fitTo: { mode: 'width', value: size } }).render().asPng()
    writeFileSync(`${dir}/${size}x${size}.png`, png)
    const entry = 6 + index * 16
    header[entry] = header[entry + 1] = size % 256
    header.writeUInt16LE(1, entry + 4)
    header.writeUInt16LE(32, entry + 6)
    header.writeUInt32LE(png.length, entry + 8)
    header.writeUInt32LE(offset, entry + 12)
    offset += png.length
    return png
  })
  // Linux panels scale the picture themselves, which only looks sharp from a larger one.
  const tray = readFileSync(`assets/icon/text-chat-overlay${channel === 'dev' ? '-dev' : ''}-small.svg`)
  writeFileSync(`${dir}/tray.png`, new Resvg(tray, { fitTo: { mode: 'width', value: 128 } }).render().asPng())
  writeFileSync(`${dir}/icon.ico`, Buffer.concat([header, ...images]))
}
