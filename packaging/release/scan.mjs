import assert from 'node:assert/strict'
import { openAsBlob } from 'node:fs'
import process from 'node:process'
import { setTimeout as sleep } from 'node:timers/promises'
import { hashes, windows } from './files.mjs'

export function passed(report, sha256) {
  const { status, stats } = report.data.attributes
  if (status === 'queued' || status === 'in-progress') return false
  assert.equal(status, 'completed')
  assert.equal(report.meta.file_info.sha256, sha256)
  assert.equal(stats.malicious, 0)
  assert(Number.isInteger(stats.suspicious) && stats.suspicious >= 0 && stats.suspicious <= 3)
  assert([stats.harmless, stats.undetected].some(count => Number.isInteger(count) && count > 0),
    'Missing engine results')
  return true
}

async function request(url, signal, body) {
  assert.equal(new globalThis.URL(url).origin, 'https://www.virustotal.com')
  const response = await globalThis.fetch(url, {
    method: body ? 'POST' : 'GET', headers: { 'x-apikey': process.env.VT_API_KEY },
    body, signal, redirect: 'error',
  })
  assert(response.ok, `VirusTotal HTTP ${response.status}`)
  return response.json()
}

async function scan(name, digest) {
  const api = 'https://www.virustotal.com/api/v3'
  const body = new globalThis.FormData()
  body.append('file', await openAsBlob('artifacts/' + name), name)
  const upload = globalThis.AbortSignal.timeout(120000)
  const { data: url } = await request(api + '/files/upload_url', upload)
  const { data: { id } } = await request(url, upload, body)
  assert(id)
  const signal = globalThis.AbortSignal.timeout(720000)
  do {
    await sleep(15000, undefined, { signal })
  } while (!passed(await request(api + '/analyses/' + encodeURIComponent(id), signal), digest))
}

if (import.meta.main) {
  assert(process.env.VT_API_KEY?.trim(), 'Missing VT_API_KEY')
  const digests = hashes(windows)
  for (const [kind, name] of Object.entries(windows)) await scan(name, digests[kind])
  process.stdout.write(JSON.stringify(digests))
}
