import assert from 'node:assert/strict'
import { execFileSync } from 'node:child_process'
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import process from 'node:process'
import test from 'node:test'
import { bridge } from '../../../packaging/bridge.mjs'
import { version as v } from '../../../packaging/release/files.mjs'

const rule = 'text-chat-overlay-keepabove.kwinrule'

function expected(product, build, channel) {
  const portable = `${product} Portable/`
  return {
    [`TextChatOverlay-${build}-Windows-Setup`]: [`${product} Setup ${v}.exe`],
    [`TextChatOverlay-${build}-Windows-Portable`]: [
      `${portable}${product} Portable ${v}.exe`, `${portable}TCOData/${channel}/KEEP-TCOData-WITH-THE-EXE.txt`,
    ],
    [`TextChatOverlay-${build}-Linux-AppImage`]: [`${product}-${v}.AppImage`, rule],
    [`TextChatOverlay-${build}-Linux-deb`]: [`${product}-${v}.deb`],
  }
}

function workspace(t, product) {
  const cwd = mkdtempSync(join(tmpdir(), 'tco-archives-'))
  t.after(() => rmSync(cwd, { recursive: true }))
  mkdirSync(join(cwd, 'artifacts'))
  mkdirSync(join(cwd, 'packaging/generated'), { recursive: true })
  writeFileSync(join(cwd, 'packaging/generated/THIRD-PARTY-NOTICES.txt'), 'notices')
  const files = [` Setup ${v}.exe`, ` Portable ${v}.exe`, `-${v}.AppImage`, `-${v}.deb`]
  for (const file of [...files.map(name => product + name), 'credential.dat']) {
    writeFileSync(join(cwd, 'artifacts', file), file)
  }
  const makeBridge = symbol => execFileSync('python3', [
    '-B', join(import.meta.dirname, 'fixture.py'), join(cwd, 'artifacts', bridge), symbol,
  ], { timeout: 5000 })
  makeBridge('TextChatServerBridge')
  const build = (...args) => execFileSync(process.execPath,
    [join(import.meta.dirname, '../../../packaging/archives/build.mjs'), ...args],
    { cwd, stdio: 'pipe', timeout: 15000 })
  const verify = archives => execFileSync('python3', [join(import.meta.dirname, 'verify.py')], {
    cwd, input: JSON.stringify(archives), timeout: 10000,
  })
  return { cwd, makeBridge, build, verify }
}

test('release ZIPs contain only the expected payload and reproducible checksums', t => {
  const { cwd, makeBridge, build, verify } = workspace(t, 'Text Chat Overlay')
  makeBridge('URLLoader')
  assert.throws(() => build(v, 'all'), /unexpectedly contains/)
  makeBridge('TextChatServerBridge')
  build(v, 'all')
  const archives = expected('Text Chat Overlay', v, 'prod')
  const outputs = () => Object.keys(archives).map(name => readFileSync(join(cwd, 'archives', name + '.zip')))
  const first = outputs()
  build(v, 'all')
  assert.deepEqual(outputs(), first)
  verify(archives)
  rmSync(join(cwd, 'artifacts', `Text Chat Overlay-${v}.deb`))
  assert.throws(() => build(v, 'linux'), /\.deb/)
})

for (const platform of ['windows', 'linux']) {
  test(`the Dev ${platform} release names its build and includes its guides`, t => {
    const { build, verify } = workspace(t, 'Text Chat Overlay Dev')
    assert.throws(() => build('0.0.0-dev.1', 'all'), /Unexpected version/)
    assert.throws(() => build(v + '-dev.3', 'mac'), /Unknown platform/)
    build(v + '-dev.3', platform)
    const archives = Object.entries(expected('Text Chat Overlay Dev', v + '-dev.3', 'dev'))
    verify(Object.fromEntries(archives.filter(([name]) => name.toLowerCase().includes('-' + platform + '-'))
      .map(([name, files]) => [name, [...files, 'DEV-BUILD.txt']])))
  })
}
