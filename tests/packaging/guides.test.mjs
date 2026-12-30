import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import test from 'node:test'
import { archive, packages } from '../../packaging/release/files.mjs'
import dev from '../../src-tauri/tauri.conf.json' with { type: 'json' }
import prod from '../../src-tauri/tauri.prod.conf.json' with { type: 'json' }

const read = path => readFileSync(join(import.meta.dirname, '../..', path), 'utf8')
const page = 'docs/build/installation.md'
const document = read(page)

test('the installation document names every archive and data folder', () => {
  for (const kind of Object.keys(packages('all'))) assert(document.includes(`\`${archive(kind, '<version>')}\``), kind)
  for (const { identifier } of [prod, dev]) assert(document.includes(`\`${identifier}\``), identifier)
})

test('the offline guide links to the document and needs the same mod versions as the setup', () => {
  const guide = read('packaging/guides/game.txt')
  assert(guide.includes(`/blob/dev/${page}\n`))
  const versions = text => ['Text Chat', 'xScal'].map(mod =>
    text.match(new RegExp(`${mod}(?:\\]\\([^)]*\\))? (\\d[\\d.]*\\d) or later`))?.[1])
  const wanted = versions(read('src/settings/RegisterSteps.tsx'))
  assert(wanted.every(Boolean))
  assert.deepEqual(versions(guide), wanted)
  assert.deepEqual(versions(document), wanted)
})
