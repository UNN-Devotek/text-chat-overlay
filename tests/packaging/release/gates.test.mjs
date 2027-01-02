import assert from 'node:assert/strict'
import { Buffer } from 'node:buffer'
import { readFileSync } from 'node:fs'
import { test } from 'node:test'
import { inspect } from '../../../packaging/release/inspect.mjs'
import { asset, packages } from '../../../packaging/release/files.mjs'
import { index, receipt, receipts, verifyAsset } from '../../../packaging/release/metadata.mjs'
import { downloads } from '../../../packaging/release/notes.mjs'
import { passed, request, scanPackages } from '../../../packaging/release/scan.mjs'

const sha256 = 'a'.repeat(64)
test('index preserves GitHub names, fixed key order and one record per line', () => {
  const file = { name: 'A-B.exe', size: 12, sha256 }
  const text = index({ a: file, b: { ...file, name: 'B.exe' } }, 'org/repo')
  const { version, files } = JSON.parse(text)
  assert.equal(text.split('\n')[1],
    `{"kind":"a","name":"A-B.exe","url":"https://github.com/org/repo/releases/download/v${version}/A-B.exe","size":12,"sha256":"${sha256}"},`)
  assert.equal(files.length, 2)
  assert.throws(() => verifyAsset({ state: 'uploaded', size: 12, digest: 'wrong' }, file))
  assert.throws(() => receipt({ a: file }, { a: 'A' }, { a: 'wrong' }))
  assert.deepEqual(JSON.parse(receipt({ a: file }, { a: 'A' }, { a: sha256 })),
    { version, files: [{ kind: 'a', sha256, result: 'passed' }] })
})

test('a release of one platform needs only the receipts of its packages', () => {
  const records = names => Object.fromEntries(Object.keys(names).map(kind => [kind, { sha256 }]))
  const hashes = names => Object.fromEntries(Object.keys(names).map(kind => [kind, sha256]))
  const [windows, linux] = [packages('windows'), packages('linux')]
  const launched = { signing: {}, launch: hashes(linux), scan: hashes(linux) }
  assert.deepEqual(Object.keys(receipts('linux', records(linux), launched)), ['receipt-launch.json', 'receipt-scan.json'])
  assert.throws(() => receipts('linux', records(linux), { ...launched, scan: {} }), /evidence/)
  assert.throws(() => receipts('windows', records(windows), { ...launched, launch: hashes(windows) }), /evidence/)
})

test('scan requires completed results for the exact file', () => {
  const stats = { malicious: 0, suspicious: 3, undetected: 17 }
  const report = { data: { attributes: { status: 'queued', stats } }, meta: { file_info: { sha256 } } }
  assert.equal(passed(report, sha256), false)
  report.data.attributes.status = 'completed'
  assert(passed(report, sha256))
  assert.throws(() => passed(report, 'wrong'))
  for (const change of [{ malicious: 1 }, { suspicious: 4 }, { suspicious: null }, { undetected: 0 }]) {
    report.data.attributes.stats = { ...stats, ...change }
    assert.throws(() => passed(report, sha256))
  }
  report.data.attributes.stats = { ...stats, malicious: 1 }
  assert(passed(report, sha256, false))
})

test('a failed package scan does not skip the other packages or pass the release', async () => {
  const names = { setup: 'Setup.exe', portable: 'Portable.exe' }
  const digests = { setup: sha256, portable: 'b'.repeat(64) }
  const calls = []
  const scan = async (name, sha256, strict) => {
    calls.push([name, sha256, strict])
    if (name === names.setup) throw new Error('Rejected verdict')
    return { sha256, flagged: 0, engines: 69 }
  }
  await assert.rejects(scanPackages(names, digests, true, scan), error =>
    error instanceof AggregateError && error.errors.length === 1
    && error.errors[0].message.includes(names.setup) && error.errors[0].cause.message === 'Rejected verdict')
  assert.deepEqual(calls, [[names.setup, digests.setup, true], [names.portable, digests.portable, true]])
})

test('the notes link every download to its scan and hold its installation steps', () => {
  const names = packages('all', 'dev')
  const records = Object.fromEntries(Object.keys(names).map(kind => [kind, { name: asset(kind, '1.0.0-dev.9'), sha256 }]))
  const scans = Object.fromEntries(Object.keys(names).map(kind => [kind, { sha256, flagged: 1, engines: 70 }]))
  const notes = downloads(records, scans, '1.0.0-dev.9', 'dev')
  for (const { name } of Object.values(records)) assert(notes.includes(`/releases/download/v1.0.0-dev.9/${name})`))
  assert.equal(notes.split(`[1 of 70 scanners report it](https://www.virustotal.com/gui/file/${sha256})`).length, 5)
  for (const step of ['Run the Setup EXE', 'Run the EXE from any local folder', '--appimage-extract-and-run', 'sudo apt install']) assert(notes.includes(step), step)
  assert(notes.includes('/blob/v1.0.0-dev.9/docs/build/installation.md'))
  scans['linux-deb'] = { ...scans['linux-deb'], sha256: 'b'.repeat(64) }
  assert.throws(() => downloads(records, scans, '1.0.0-dev.9', 'dev'), /stale scan/)
})

test('reject embedded test trust and probe registration', () => {
  inspect(Buffer.from('probe is a window field'))
  assert.throws(() => inspect(Buffer.from('acl:allow-probe')))
  assert.throws(() => inspect(Buffer.from('{"cmd":"probe"}')))
  const pem = readFileSync('tests/relay/tls/ca.pem')
  assert.throws(() => inspect(pem))
  assert.throws(() => inspect(Buffer.from(pem.toString().replace(/-----.+-----/g, ''), 'base64')))
})

test('scan upgrades upload URLs and tolerates transient errors only while reading', async t => {
  const api = 'https://www.virustotal.com/api/v3'
  const fetch = t.mock.method(globalThis, 'fetch', async url => {
    assert.equal(url.protocol, 'https:')
    return { status: 429 }
  })
  await assert.rejects(request('https://example.org/upload', undefined, {}))
  await assert.rejects(request('https://bigfiles.virustotal.com.example.org/upload', undefined, {}))
  assert.equal(fetch.mock.callCount(), 0)
  await assert.rejects(request('https://bigfiles.virustotal.com/upload', undefined, {}), /HTTP 429/)
  await assert.rejects(request('http://www.virustotal.com/upload', undefined, {}), /HTTP 429/)
  assert.equal(await request(api + '/analyses/id'), null)
  fetch.mock.mockImplementation(async () => ({ status: 503 }))
  assert.equal(await request(api + '/analyses/id'), null)
  assert.equal(await request(api + '/files/upload_url'), null)
  await assert.rejects(request('https://www.virustotal.com/upload', undefined, {}), /HTTP 503/)
})
