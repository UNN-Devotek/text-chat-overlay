import { mkdirSync, readFileSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import dev from '../src-tauri/tauri.conf.json' with { type: 'json' }
import prod from '../src-tauri/tauri.prod.conf.json' with { type: 'json' }

const folder = join(import.meta.dirname, 'guides')

/** Writes the guide of a package and returns its path. */
export function writeGuide(kind, channel) {
  const { productName, mainBinaryName, identifier, version } = channel === 'dev' ? dev : prod
  const parts = [kind, ...(kind.startsWith('linux') ? ['linux'] : []), 'game']
  const path = `packaging/generated/${kind}.txt`
  mkdirSync('packaging/generated', { recursive: true })
  const guide = parts.map(part => readFileSync(join(folder, part + '.txt'), 'utf8')).join('\n')
  writeFileSync(path, guide.replaceAll('<product>', productName)
    .replaceAll('<package>', mainBinaryName).replaceAll('<profile>', identifier).replaceAll('<version>', version))
  return path
}
