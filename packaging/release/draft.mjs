import assert from 'node:assert/strict'
import { execFileSync } from 'node:child_process'
import { readdirSync, writeFileSync } from 'node:fs'
import process from 'node:process'
import { measure, packages, products, stage, version } from './files.mjs'
import { index, receipts, verifyAsset } from './metadata.mjs'
import { downloads } from './notes.mjs'

const { GITHUB_REPOSITORY, GITHUB_SHA, PLATFORM, SIGNING, WINDOWS_LAUNCH, LINUX_LAUNCH, SCAN } = process.env
const tag = 'v' + version
const gh = (...args) => execFileSync('gh', args, { encoding: 'utf8', maxBuffer: 64 * 1024 * 1024 })
const api = (...args) => JSON.parse(gh('api', ...args))

assert.deepEqual(readdirSync('artifacts').sort(), Object.values(packages(PLATFORM)).sort())
const records = stage(version, PLATFORM)
for (const [kind, name] of Object.entries({ 'install-sh': 'install.sh', 'uninstall-sh': 'uninstall.sh' })) {
  const path = 'packaging/cli/' + name
  records[kind] = { path, name, ...measure(path) }
}
// The jobs of a platform that is not part of the release leave no output.
const evidence = text => text ? JSON.parse(text) : {}
const scans = evidence(SCAN)
const metadata = receipts(PLATFORM, records, {
  signing: evidence(SIGNING),
  launch: { ...evidence(WINDOWS_LAUNCH), ...evidence(LINUX_LAUNCH) },
  scan: Object.fromEntries(Object.entries(scans).map(([kind, { sha256 }]) => [kind, sha256])),
})
const released = Object.fromEntries(Object.keys(packages(PLATFORM)).map(kind => [kind, records[kind]]))
// The check before the publication refuses this first line.
const body = 'Write the release notes here.\n\n' + downloads(released, scans, version)

const paths = Object.values(records).map(({ path }) => path)
const releases = `repos/${GITHUB_REPOSITORY}/releases`
const matches = api('--paginate', '--slurp', releases + '?per_page=100').flat().filter(r => r.tag_name === tag)
assert(!matches.some(r => !r.draft), `Release ${tag} is already public`)
if (matches.length) throw new Error('Delete existing draft before retrying: ' + matches.map(r => r.html_url).join(', '))
const { id } = api(releases, '-f', 'tag_name=' + tag, '-f', 'target_commitish=' + GITHUB_SHA,
  '-f', 'name=' + products.prod + ' ' + version, '-F', 'draft=true', '-f', 'body=' + body)
const endpoint = releases + '/' + id
gh('release', 'upload', tag, ...paths)
const draft = api(endpoint)
assert(draft.draft && draft.tag_name === tag && draft.target_commitish === GITHUB_SHA, 'Unexpected draft')
for (const record of Object.values(records)) {
  const asset = draft.assets.find(({ name }) => name === record.name)
  assert(asset, 'Missing asset: ' + record.name)
  verifyAsset(asset, record)
}
metadata['index.json'] = index(records, GITHUB_REPOSITORY)
metadata['SHA256SUMS.txt'] = Object.values(records).map(r => `${r.sha256}  ${r.name}\n`).join('')
for (const [name, content] of Object.entries(metadata)) writeFileSync(name, content)
gh('release', 'upload', tag, ...Object.keys(metadata))
const final = api(endpoint)
assert(final.draft)
const expected = Object.values(records).concat(Object.keys(metadata).map(name => ({ name, ...measure(name) })))
assert.equal(final.assets.length, expected.length)
for (const record of expected) {
  verifyAsset(final.assets.find(asset => asset.name === record.name), record)
}
