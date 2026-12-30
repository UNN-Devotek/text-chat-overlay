import assert from 'node:assert/strict'
import { createHash } from 'node:crypto'
import { copyFileSync, mkdirSync, readFileSync, statSync } from 'node:fs'
import process from 'node:process'
import dev from '../../src-tauri/tauri.conf.json' with { type: 'json' }
import prod from '../../src-tauri/tauri.prod.conf.json' with { type: 'json' }

export const { version } = prod
assert.match(version, /^(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)$/)
assert.equal(dev.version, version)

export const products = { prod: prod.productName, dev: dev.productName }

/** The file names in `artifacts/`. `platform` is all, windows or linux. */
export function packages(platform, channel = 'prod') {
  assert(['all', 'windows', 'linux'].includes(platform), `Unknown platform: ${platform}`)
  const product = products[channel]
  return {
    ...(platform !== 'linux' && {
      'windows-setup': `${product} Setup ${version}.exe`,
      'windows-portable': `${product} Portable ${version}.exe`,
    }),
    ...(platform !== 'windows' && {
      'linux-appimage': `${product}-${version}.AppImage`,
      'linux-deb': `${product}-${version}.deb`,
    }),
  }
}

const suffixes = {
  'windows-setup': 'Windows-Setup.exe',
  'windows-portable': 'Windows-Portable.exe',
  'linux-appimage': 'Linux-x64.AppImage',
  'linux-deb': 'Linux-x64.deb',
}

/** The name of a download. GitHub renames an asset with a space, so it has none. */
export const asset = (kind, build = version) => `TextChatOverlay-${build}-${suffixes[kind]}`

/** Copies the packages under their download names to `release/` and returns their records. */
export function stage(build, platform, channel = 'prod') {
  mkdirSync('release', { recursive: true })
  return Object.fromEntries(Object.entries(packages(platform, channel)).map(([kind, file]) => {
    const name = asset(kind, build)
    copyFileSync('artifacts/' + file, 'release/' + name)
    return [kind, { path: 'release/' + name, name, ...measure('release/' + name) }]
  }))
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
  process.stdout.write(JSON.stringify(hashes(packages(process.platform === 'win32' ? 'windows' : 'linux'))))
}
