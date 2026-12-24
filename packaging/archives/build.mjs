import assert from 'node:assert/strict'
import { execFileSync } from 'node:child_process'
import { mkdirSync } from 'node:fs'
import { join } from 'node:path'
import process from 'node:process'
import { extractBridge } from '../bridge.mjs'
import { writeGuide } from '../guides.mjs'
import { archive, packages, products, version } from '../release/files.mjs'

const [, , build, platform] = process.argv
const channel = build === version ? 'prod' : 'dev'
if (channel === 'dev') assert(build.startsWith(version + '-dev.'), `Unexpected version: ${build}`)

const root = join(import.meta.dirname, '../..')
const rule = 'text-chat-overlay-keepabove.kwinrule'
const portable = `${products[channel]} Portable/`
const extras = {
  'windows-portable': {
    [`${portable}TCOData/${channel}/KEEP-TCOData-WITH-THE-EXE.txt`]:
      join(root, 'packaging/guides/KEEP-TCOData-WITH-THE-EXE.txt'),
  },
  'linux-appimage': { [rule]: join(root, 'packaging/linux', rule) },
}
const common = {
  'Server Bridge/Data/TextChatServerBridge.ba2': extractBridge('artifacts'),
  'Server Bridge/INSTALL.txt': join(root, 'bridge-mod/INSTALL.txt'),
  'THIRD-PARTY-NOTICES.txt': 'packaging/generated/THIRD-PARTY-NOTICES.txt',
  ...(channel === 'dev' && { 'DEV-BUILD.txt': join(root, 'packaging/guides/DEV-BUILD.txt') }),
}

mkdirSync('archives', { recursive: true })
for (const [kind, name] of Object.entries(packages(platform, channel))) {
  const payload = {
    [(kind === 'windows-portable' ? portable : '') + name]: join('artifacts', name),
    'INSTALL.txt': writeGuide(kind, channel),
    ...extras[kind],
    ...common,
  }
  execFileSync('python3', [join(import.meta.dirname, 'write_zip.py'), join('archives', archive(kind, build))], {
    input: JSON.stringify(payload),
  })
}
