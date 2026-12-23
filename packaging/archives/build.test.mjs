import assert from 'node:assert/strict'
import { execFileSync } from 'node:child_process'
import { mkdirSync, mkdtempSync, readFileSync, renameSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import process from 'node:process'
import test from 'node:test'
import prod from '../../src-tauri/tauri.prod.conf.json' with { type: 'json' }

const v = prod.version
const p = 'Text Chat Overlay'
const setup = `${p} Setup ${v}.exe`
const portable = `${p} Portable ${v}`
const exe = portable + '.exe'
const image = `${p}-${v}.AppImage`
const deb = `${p}-${v}.deb`
const bridge = `TextChatServerBridge-${v}-prod.zip`
const rule = 'text-chat-overlay-keepabove.kwinrule'
const notices = 'THIRD-PARTY-NOTICES.txt'
const portableFiles = [exe, 'README.txt', 'TCOData/prod/KEEP-TCOData-WITH-THE-EXE.txt']
const expected = {
  [`${p} Setup ${v} (Windows)`]: [setup, 'INSTALL-WINDOWS.txt'],
  [portable]: portableFiles,
  [`${image} (Linux)`]: [image, deb, rule, 'INSTALL-LINUX.txt'],
  [`${p} Setup ${v} (Windows)-Nexus`]: [setup, 'INSTALL-WINDOWS-NEXUS.txt'],
  [`${portable} (Windows)-Nexus`]: portableFiles,
  [`${p} ${v} (Linux AppImage)-Nexus`]: [image, rule, 'INSTALL-LINUX-APPIMAGE-NEXUS.txt'],
  [`${p} ${v} (Linux .deb)-Nexus`]: [deb, 'INSTALL-LINUX-DEB-NEXUS.txt'],
}

test('release ZIPs contain only the expected payload and reproducible checksums', t => {
  const cwd = mkdtempSync(join(tmpdir(), 'tco-archives-'))
  t.after(() => rmSync(cwd, { recursive: true }))
  function fixture(dir, name) {
    mkdirSync(join(cwd, dir), { recursive: true })
    writeFileSync(join(cwd, dir, name), name)
  }
  for (const file of [setup, exe, image, deb, 'credential.dat']) fixture('raw', file)
  for (const file of Object.values(expected).flat().concat('INSTALL-WINDOWS-PORTABLE.txt')) {
    if (file.startsWith('INSTALL-')) fixture('packaging/guides', file)
  }
  fixture('packaging/linux', rule)
  fixture('packaging/generated', notices)
  const build = () => execFileSync(process.execPath, [join(import.meta.dirname, 'build.mjs'), 'raw', 'out'],
    { cwd, stdio: 'pipe', timeout: 15000 })
  const makeBridge = channel => execFileSync('python3', [
    '-B', join(import.meta.dirname, 'fixture.py'), join(cwd, 'raw', bridge), channel,
  ], { timeout: 5000 })
  makeBridge('dev')
  assert.throws(build, /Unexpected bridge channel/)
  makeBridge('prod')
  build()
  const outputs = () => Object.keys(expected).map(name => readFileSync(join(cwd, 'out', name + '.zip')))
  const first = outputs()
  build()
  assert.deepEqual(outputs(), first)
  execFileSync('python3', [join(import.meta.dirname, 'verify.py')], {
    cwd, input: JSON.stringify({ expected, portable, bridge, notices, v }), timeout: 10000,
  })

  const wrong = join(cwd, 'raw', 'Text Chat Overlay-0.0.0.deb')
  const original = join(cwd, 'raw', deb)
  renameSync(original, wrong)
  assert.throws(build, /Expected exactly one/)
  fixture('raw', deb)
  assert.throws(build, /Expected exactly one/)
  rmSync(original)
  rmSync(wrong)
  assert.throws(build, /Expected exactly one/)
})
