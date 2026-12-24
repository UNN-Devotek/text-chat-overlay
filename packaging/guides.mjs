import { mkdirSync, readFileSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'

const folder = join(import.meta.dirname, 'guides')

/** Writes the guide of a package and returns its path. */
export function writeGuide(kind) {
  const parts = [kind, ...(kind.startsWith('linux') ? ['linux'] : []), 'game']
  const path = `packaging/generated/${kind}.txt`
  mkdirSync('packaging/generated', { recursive: true })
  writeFileSync(path, parts.map(part => readFileSync(join(folder, part + '.txt'), 'utf8')).join('\n'))
  return path
}
