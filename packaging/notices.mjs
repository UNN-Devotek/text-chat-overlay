import { execFileSync } from 'node:child_process'
import { createHash } from 'node:crypto'
import { mkdirSync, readFileSync, readdirSync, writeFileSync } from 'node:fs'
import { basename, dirname, join, normalize } from 'node:path'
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
  if (dir && !pkg.dev) components.set(dir, { ...pkg, name: dir.split('node_modules/').at(-1), dir: normalize(dir) })
}

const groups = new Map()
function include(label, text) {
  if (!groups.has(text)) groups.set(text, new Set())
  groups.get(text).add(label)
}

function read(path) {
  return readFileSync(path, 'utf8').replaceAll('\r\n', '\n').trim()
}

function* noticesIn(dir) {
  for (const entry of readdirSync(dir, { withFileTypes: true })) {
    const path = join(dir, entry.name)
    if (entry.isDirectory()) {
      if (!/^(tests?|examples?|bench(es)?|node_modules)$/i.test(entry.name)) yield* noticesIn(path)
    } else if (entry.isFile() && /^(licen[cs]e|copying|unlicense|copyright|notice)([._-]|$)/i.test(entry.name)
        && !/\.spdx$/i.test(entry.name)) {
      yield path
    }
  }
}

const mit = read('packaging/archives/licenses/MIT.txt')
for (const { name, version, license, dir, license_file, authors, repository } of components.values()) {
  if (!license?.trim()) throw new Error(`Missing license for ${name} ${version}`)
  const label = `${name} ${version} (${license})`
  const files = new Set(noticesIn(dir))
  if (license_file) files.add(join(dir, license_file))
  let licensed = false
  for (const path of files) {
    const text = read(path)
    if (!text) continue
    include(label, text)
    if (dirname(path) === dir && !/^(copyright|notice)/i.test(basename(path))) licensed = true
  }
  if (!licensed) {
    const text = ['MIT', 'Apache-2.0 OR MIT'].includes(license) ? mit
      : read(`packaging/archives/licenses/${license}.txt`)
    include(`${label}\nAuthors: ${authors?.join(', ') || 'unspecified'}\nRepository: ${repository || 'unspecified'}`, text)
  }
}

const snapshot = createHash('sha256').update(readFileSync('src/chat/emoji.json')).digest('hex')
include(`Missive emoji data, snapshot SHA-256 ${snapshot} (MIT)`, read('src/chat/emoji.LICENSE'))
for (const [label, file] of [
  ['NSIS, the program of the Windows setup', 'NSIS'],
  ['nsis-tauri-utils, plugin of the Windows setup (Apache-2.0 OR MIT)', 'nsis-tauri-utils'],
  ['AppImage runtime, the start of the AppImage (MIT)', 'AppImage-runtime'],
  ['linuxdeploy-plugin-gtk, start script in the AppImage (MIT)', 'linuxdeploy-plugin-gtk'],
  ['Libraries in the AppImage', 'AppImage-libraries'],
]) include(label, read(`packaging/archives/licenses/${file}.txt`))
const separator = '\n\n=== END OF THIRD-PARTY NOTICE ===\n\n'
for (const text of groups.keys()) {
  if (text.includes(separator.trim())) throw new Error('Ambiguous notice separator')
}
const notices = [...groups].map(([text, labels]) => [...labels].sort().join('\n') + '\n\n' + text)
mkdirSync('packaging/generated', { recursive: true })
writeFileSync('packaging/generated/THIRD-PARTY-NOTICES.txt', notices.sort().join(separator) + '\n')
