import assert from 'node:assert/strict'
import { readFileSync, writeFileSync } from 'node:fs'
import process from 'node:process'
import { guide } from '../guides.mjs'
import { stage, version } from './files.mjs'

const repository = 'https://github.com/UNN-Devotek/text-chat-overlay'
const uses = {
  'windows-setup': 'Windows, installed. Recommended',
  'windows-portable': 'Windows, one file without an installation',
  'linux-appimage': 'Linux, every distribution and Steam Deck',
  'linux-deb': 'Debian, Ubuntu and distributions based on them',
}

const installSteps = (kind, channel) => {
  const steps = /^INSTALL\n([^]*?)\n\n[A-Z]+\n/m.exec(guide(kind, channel))
  assert(steps, `The guide of ${kind} has no installation part`)
  return steps[1]
}

/** The downloads with their scans and the installation steps, for the notes of a release. */
export function downloads(records, scans, build, channel = 'prod') {
  const tree = `${repository}/blob/v${build}`
  const kinds = Object.keys(records)
  const rows = kinds.map(kind => {
    const { name, sha256 } = records[kind]
    const { sha256: scanned, flagged, engines } = scans[kind]
    assert.equal(scanned, sha256, `Missing or stale scan for ${kind}`)
    return `| [${name}](${repository}/releases/download/v${build}/${name}) | ${uses[kind]} | `
      + `[${flagged} of ${engines} scanners report it](https://www.virustotal.com/gui/file/${sha256}) |`
  })
  const steps = kinds.map(kind =>
    `<details><summary>${uses[kind].replace('. Recommended', '')}</summary>\n\n\`\`\`text\n${installSteps(kind, channel)}\n\`\`\`\n\n</details>`)
  return ['## Download', '| File | For | VirusTotal |\n| --- | --- | --- |\n' + rows.join('\n'),
    '## Install', ...steps,
    `The [installation guide](${tree}/docs/build/installation.md) covers requirements, first start, update, removal and problems.`
      + (channel === 'dev' ? ` A Dev build needs the [sign-in steps](${tree}/packaging/guides/DEV-BUILD.txt).` : ''),
  ].join('\n\n') + '\n'
}

if (import.meta.main) {
  const [build, platform, scans] = process.argv.slice(2)
  assert(build.startsWith(version + '-dev.'), `Unexpected version: ${build}`)
  const records = stage(build, platform, 'dev')
  const intro = readFileSync('packaging/release/dev-notes.md', 'utf8').trim()
  writeFileSync('notes.md', intro + '\n\n' + downloads(records, JSON.parse(readFileSync(scans, 'utf8')), build, 'dev'))
  writeFileSync('release/SHA256SUMS.txt', Object.values(records).map(r => `${r.sha256}  ${r.name}\n`).join(''))
}
