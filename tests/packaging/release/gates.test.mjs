import assert from 'node:assert/strict'
import { Buffer } from 'node:buffer'
import { readFileSync } from 'node:fs'
import { test } from 'node:test'
import { inspect } from '../../../packaging/release/inspect.mjs'
import { packages } from '../../../packaging/release/files.mjs'
import { index, receipt, receipts, verifyAsset } from '../../../packaging/release/metadata.mjs'
import { passed, request } from '../../../packaging/release/scan.mjs'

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
  const launched = { signing: {}, launch: hashes(linux), scan: {} }
  assert.deepEqual(Object.keys(receipts('linux', records(linux), launched)), ['receipt-launch.json'])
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
  assert.equal(fetch.mock.callCount(), 0)
  await assert.rejects(request('http://www.virustotal.com/upload', undefined, {}), /HTTP 429/)
  assert.equal(await request(api + '/analyses/id'), null)
  fetch.mock.mockImplementation(async () => ({ status: 503 }))
  assert.equal(await request(api + '/analyses/id'), null)
  assert.equal(await request(api + '/files/upload_url'), null)
  await assert.rejects(request('https://www.virustotal.com/upload', undefined, {}), /HTTP 503/)
})
