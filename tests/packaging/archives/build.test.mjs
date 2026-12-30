import assert from 'node:assert/strict'
import { execFileSync } from 'node:child_process'
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import process from 'node:process'
import test from 'node:test'
import { asset } from '../../../packaging/release/files.mjs'

const portable = 'Text Chat Overlay Portable/'
const expected = {
  'windows-setup': [asset('windows-setup')],
  'windows-portable': [portable + asset('windows-portable'), `${portable}TCOData/prod/KEEP-TCOData-WITH-THE-EXE.txt`],
  'linux-appimage': [asset('linux-appimage'), 'text-chat-overlay-keepabove.kwinrule'],
  'linux-deb': [asset('linux-deb')],
}

test('the archives for Nexus Mods hold only the expected files and are reproducible', t => {
  const cwd = mkdtempSync(join(tmpdir(), 'tco-archives-'))
  t.after(() => rmSync(cwd, { recursive: true }))
  mkdirSync(join(cwd, 'packaging/generated'), { recursive: true })
  writeFileSync(join(cwd, 'packaging/generated/THIRD-PARTY-NOTICES.txt'), 'notices')
  const run = kinds => {
    for (const folder of ['verified', 'archives']) rmSync(join(cwd, folder), { recursive: true, force: true })
    mkdirSync(join(cwd, 'verified'))
    for (const name of [...kinds.map(kind => asset(kind)), 'credential.dat']) writeFileSync(join(cwd, 'verified', name), name)
    execFileSync(process.execPath, [join(import.meta.dirname, '../../../packaging/archives/build.mjs')],
      { cwd, stdio: 'pipe', timeout: 15000 })
    execFileSync('python3', [join(import.meta.dirname, 'verify.py')], {
      cwd, input: JSON.stringify(Object.fromEntries(kinds.map(kind => [kind, expected[kind]]))), timeout: 10000,
    })
    return kinds.map(kind => readFileSync(join(cwd, 'archives', kind + '.zip')))
  }
  const kinds = Object.keys(expected)
  assert.deepEqual(run(kinds), run(kinds))
  run(kinds.filter(kind => kind.startsWith('linux')))
})
