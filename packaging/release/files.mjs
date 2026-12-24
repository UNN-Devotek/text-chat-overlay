import assert from 'node:assert/strict'
import { createHash } from 'node:crypto'
import { readFileSync, statSync } from 'node:fs'
import process from 'node:process'
import config from '../../src-tauri/tauri.prod.conf.json' with { type: 'json' }

export const { version, productName: product } = config
assert.match(version, /^(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)$/)
assert.equal(product, 'Text Chat Overlay')
const setup = `${product} Setup ${version}`
const portable = `${product} Portable ${version}`
const image = `${product}-${version}.AppImage`
const mod = readFileSync(new globalThis.URL('../../bridge-mod/package.py', import.meta.url), 'utf8')
export const bridgeOf = channel => `TextChatServerBridge-${mod.match(/^VERSION = "([\d.]+)"$/m)[1]}-${channel}.zip`
export const bridge = bridgeOf('prod')

export const windows = {
  'windows-setup': setup + '.exe',
  'windows-portable': portable + '.exe',
}
export const linux = {
  'linux-appimage': image,
  'linux-deb': `${product}-${version}.deb`,
}
export const archives = {
  'website-windows-setup': setup + ' (Windows).zip',
  'website-windows-portable': portable + '.zip',
  'website-linux': image + ' (Linux).zip',
  'nexus-windows-setup': setup + ' (Windows)-Nexus.zip',
  'nexus-windows-portable': portable + ' (Windows)-Nexus.zip',
  'nexus-linux-appimage': `${product} ${version} (Linux AppImage)-Nexus.zip`,
  'nexus-linux-deb': `${product} ${version} (Linux .deb)-Nexus.zip`,
}

export function measure(path) {
  const size = statSync(path).size
  assert(size > 0, `Empty file: ${path}`)
  return { size, sha256: createHash('sha256').update(readFileSync(path)).digest('hex') }
}

export function hashes(names) {
  return Object.fromEntries(Object.entries(names).map(([kind, name]) =>
    [kind, measure('artifacts/' + name).sha256]))
}

if (import.meta.main) {
  const files = process.platform === 'win32' ? windows : linux
  process.stdout.write(JSON.stringify(hashes(files)))
}
