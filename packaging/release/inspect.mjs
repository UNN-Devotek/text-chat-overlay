import assert from 'node:assert/strict'
import { Buffer } from 'node:buffer'
import { readFileSync } from 'node:fs'
import process from 'node:process'

const pem = readFileSync(new globalThis.URL('../../tests/relay/tls/ca.pem', import.meta.url), 'ascii')
const base64 = pem.replace(/-----.+-----|\s/g, '')
const der = Buffer.from(base64, 'base64')

export function inspect(bytes) {
  assert(!bytes.includes(der) && !bytes.includes(base64.slice(32, 64)), 'loopback-relay certificate')
  // The isolation hook may mention probe even when the command is disabled.
  for (const marker of ['allow-probe', 'deny-probe', '__cmd__probe', '"cmd":"probe"', 'TCO_PROFILE_LOCAL']) {
    assert(!bytes.includes(marker), 'probe command')
  }
}

if (import.meta.main) {
  assert(process.argv.length > 2)
  for (const path of process.argv.slice(2)) inspect(readFileSync(path))
}
