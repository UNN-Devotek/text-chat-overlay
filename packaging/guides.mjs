import { mkdirSync, readFileSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import dev from '../src-tauri/tauri.conf.json' with { type: 'json' }
import prod from '../src-tauri/tauri.prod.conf.json' with { type: 'json' }

const folder = join(import.meta.dirname, 'guides')

export function guide(kind, channel) {
  const { productName, mainBinaryName, identifier, version } = channel === 'dev' ? dev : prod
  const parts = [kind, ...(kind.startsWith('linux') ? ['linux'] : []), 'game']
  return parts.map(part => readFileSync(join(folder, part + '.txt'), 'utf8')).join('\n')
    .replaceAll('<product>', productName).replaceAll('<package>', mainBinaryName)
    .replaceAll('<profile>', identifier).replaceAll('<version>', version)
}

/** Writes the guide of a package and returns its path. */
export function writeGuide(kind, channel) {
  const path = `packaging/generated/${kind}.txt`
  mkdirSync('packaging/generated', { recursive: true })
  writeFileSync(path, guide(kind, channel))
  return path
}
