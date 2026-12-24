import assert from 'node:assert/strict'
import { packages, version } from './files.mjs'

export function receipt(records, names, evidence) {
  const files = Object.keys(names).map(kind => {
    const { sha256 } = records[kind]
    assert.match(sha256, /^[0-9a-f]{64}$/)
    assert.equal(evidence[kind], sha256, `Missing or stale evidence for ${kind}`)
    return { kind, sha256, result: 'passed' }
  })
  return JSON.stringify({ version, files }) + '\n'
}

export function receipts(platform, records, { signing, launch, scan }) {
  const windows = packages('windows')
  return {
    'receipt-launch.json': receipt(records, packages(platform), launch),
    ...(platform !== 'linux' && {
      'receipt-signing.json': receipt(records, windows, signing),
      'receipt-scan.json': receipt(records, windows, scan),
    }),
  }
}

export function index(records, repository) {
  const names = new Set()
  const lines = Object.entries(records).map(([kind, { name, size, sha256 }]) => {
    assert.match(name, /^[\w.()-]+$/)
    assert(!names.has(name))
    names.add(name)
    // Draft download URLs can contain a temporary untagged ID.
    const url = `https://github.com/${repository}/releases/download/v${version}/${name}`
    return JSON.stringify({ kind, name, url, size, sha256 })
  })
  return `{"version":"${version}","files":[\n${lines.join(',\n')}\n]}\n`
}

export function verifyAsset(asset, record) {
  assert.equal(asset.state, 'uploaded')
  assert.equal(asset.size, record.size)
  assert.equal(asset.digest, 'sha256:' + record.sha256)
}
