import assert from 'node:assert/strict'
import { openAsBlob } from 'node:fs'
import process from 'node:process'
import { setTimeout as sleep } from 'node:timers/promises'
import { hashes, packages } from './files.mjs'

const ORIGINS = ['https://www.virustotal.com', 'https://bigfiles.virustotal.com']

/** Whether the scan is complete. A Prod release also needs a clean result. */
export function passed(report, sha256, strict = true) {
  const { status, stats } = report.data.attributes
  if (status === 'queued' || status === 'in-progress') return false
  assert.equal(status, 'completed')
  assert.equal(report.meta.file_info.sha256, sha256)
  if (strict) assert.equal(stats.malicious, 0)
  if (strict) assert(Number.isInteger(stats.suspicious) && stats.suspicious >= 0 && stats.suspicious <= 3)
  assert([stats.harmless, stats.undetected].some(count => Number.isInteger(count) && count > 0),
    'Missing engine results')
  return true
}

export async function request(address, signal, body) {
  const url = new globalThis.URL(address)
  if (url.protocol === 'http:') url.protocol = 'https:'
  // The key goes only to VirusTotal, which takes files at an address of its own.
  assert(ORIGINS.includes(url.origin), `Unexpected address: ${url.origin}`)
  const response = await globalThis.fetch(url, {
    method: body ? 'POST' : 'GET', headers: { 'x-apikey': process.env.VT_API_KEY },
    body, signal, redirect: 'error',
  })
  if (!body && (response.status === 429 || response.status >= 500)) return null
  assert(response.ok, `VirusTotal HTTP ${response.status}`)
  return response.json()
}

async function poll(address, signal) {
  for (;;) {
    const reply = await request(address, signal)
    if (reply) return reply
    await sleep(15000, undefined, { signal })
  }
}

async function scan(name, sha256, strict) {
  const api = 'https://www.virustotal.com/api/v3'
  const body = new globalThis.FormData()
  body.append('file', await openAsBlob('artifacts/' + name), name)
  const upload = globalThis.AbortSignal.timeout(300000)
  const { data: url } = await poll(api + '/files/upload_url', upload)
  const { data: { id } } = await request(url, upload, body)
  assert(id)
  const signal = globalThis.AbortSignal.timeout(720000)
  for (;;) {
    await sleep(15000, undefined, { signal })
    const report = await poll(api + '/analyses/' + encodeURIComponent(id), signal)
    if (!passed(report, sha256, strict)) continue
    const { malicious, suspicious, harmless, undetected } = report.data.attributes.stats
    const flagged = malicious + suspicious
    return { sha256, flagged, engines: flagged + harmless + undetected }
  }
}

export async function scanPackages(names, digests, strict, scanFile = scan) {
  const results = {}
  const failures = []
  for (const [kind, name] of Object.entries(names)) {
    process.stderr.write(`Scanning ${name} (${digests[kind]}) on VirusTotal\n`)
    try {
      const result = await scanFile(name, digests[kind], strict)
      results[kind] = result
      process.stderr.write(`Scan passed for ${name}: ${result.flagged} flags across ${result.engines} engines\n`)
    } catch (cause) {
      failures.push(new Error(`Scan failed for ${name} (${digests[kind]})`, { cause }))
    }
  }
  if (failures.length) throw new AggregateError(failures, 'Package scan failed')
  return results
}

if (import.meta.main) {
  assert(process.env.VT_API_KEY?.trim(), 'Missing VT_API_KEY')
  const [platform, channel = 'prod'] = process.argv.slice(2)
  const names = packages(platform, channel)
  const results = await scanPackages(names, hashes(names), channel === 'prod')
  process.stdout.write(JSON.stringify(results))
}
