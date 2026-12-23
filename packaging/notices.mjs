import { execFileSync } from 'node:child_process'
import { createHash } from 'node:crypto'
import { mkdirSync, readFileSync, readdirSync, writeFileSync } from 'node:fs'
import { dirname, join } from 'node:path'
import lock from '../package-lock.json' with { type: 'json' }

const components = new Map()
for (const target of ['x86_64-pc-windows-msvc', 'x86_64-unknown-linux-gnu']) {
  const { resolve, packages } = JSON.parse(execFileSync('cargo', [
    'metadata', '--format-version', '1', '--locked', '--manifest-path', 'src-tauri/Cargo.toml',
    '--filter-platform', target, '--features', 'prod',
  ], { maxBuffer: 64 * 1024 * 1024 }))
  const nodes = new Map(resolve.nodes.map(node => [node.id, node]))
  const included = new Set([resolve.root])
  for (const id of included) {
    for (const dep of nodes.get(id).deps) {
      if (dep.dep_kinds.some(edge => edge.kind === null)) included.add(dep.pkg)
    }
  }
  for (const pkg of packages) {
    if (included.has(pkg.id) && pkg.id !== resolve.root) {
      components.set(pkg.id, { ...pkg, dir: dirname(pkg.manifest_path) })
    }
  }
}

for (const [dir, pkg] of Object.entries(lock.packages)) {
  if (dir && !pkg.dev) components.set(dir, { ...pkg, name: dir.split('node_modules/').at(-1), dir })
}

const groups = new Map()
const examples = new Map()
const missing = []
function include(label, text) {
  if (!groups.has(text)) groups.set(text, new Set())
  groups.get(text).add(label)
}

function read(path) {
  return readFileSync(path, 'utf8').replaceAll('\r\n', '\n').trim()
}

for (const { name, version, license, dir, license_file } of components.values()) {
  if (!license?.trim()) throw new Error(`Missing license for ${name} ${version}`)
  const label = `${name} ${version} (${license})`
  const files = readdirSync(dir, { withFileTypes: true })
    .filter(file => file.isFile() && /^(licen[cs]e|copying|unlicense)([._-]|$)/i.test(file.name))
    .map(file => join(dir, file.name))
  if (license_file) files.push(join(dir, license_file))
  const texts = files.sort().map(read).filter(Boolean)
  if (!texts.length) missing.push({ label, license })
  else {
    for (const text of texts) include(label, text)
    examples.set(license, { name, texts })
  }
}

for (const { label, license } of missing) {
  const example = examples.get(license)
  if (!example) throw new Error(`Missing license text for ${label}`)
  for (const text of example.texts) include(`${label} — license text from ${example.name}`, text)
}
const snapshot = createHash('sha256').update(read('src/chat/emoji.json')).digest('hex')
include(`Missive emoji data, snapshot SHA-256 ${snapshot} (MIT)`, read('src/chat/emoji.LICENSE'))
const notices = [...groups].map(([text, labels]) => [...labels].sort().join('\n') + '\n\n' + text)
mkdirSync('packaging/generated', { recursive: true })
writeFileSync('packaging/generated/THIRD-PARTY-NOTICES.txt', notices.sort().join('\n\n---\n\n') + '\n')
