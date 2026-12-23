import assert from 'node:assert/strict'
import { spawnSync } from 'node:child_process'
import { createHash } from 'node:crypto'
import { fileURLToPath } from 'node:url'
import { createServer, type RequestListener } from 'node:http'
import { test, type TestContext } from 'node:test'
import { config } from './config.ts'
import { check, publish } from './check.ts'
import { message, post } from './discord.ts'
import { plan, platforms } from './nexus.ts'

const env = {
  RELEASE_VERSION: '1.0.0', GITHUB_REPOSITORY: 'owner/repo', GITHUB_TOKEN: 'fixture-github',
  NEXUS_API_KEY: 'fixture-nexus', NEXUS_GAME_DOMAIN: 'fallout76', NEXUS_MOD_ID: '12',
  NEXUS_MOD_FILE_ID_LINUX: '21', NEXUS_MOD_FILE_ID_LINUX_DEB: '22', NEXUS_SKIP_WINDOWS: 'true',
  DISCORD_RELEASE_WEBHOOK_URL: 'https://discord.com/api/webhooks/1/fixture-webhook',
}
const settings = config('check', env)

async function serve(t: TestContext, handler: RequestListener) {
  const server = createServer(handler)
  await new Promise<void>(resolve => server.listen(0, '127.0.0.1', resolve))
  t.after(() => { server.close() })
  const address = server.address()
  assert(address && typeof address !== 'string')
  return 'http://127.0.0.1:' + address.port
}

test('reports invalid names together without credential values', () => {
  for (const version of ['1.0.0-dev.1', '1.0.0-rc.1', 'v1.0.0']) {
    assert.throws(() => config('check', {
      ...env, RELEASE_VERSION: version, NEXUS_MOD_ID: '4082', NEXUS_API_KEY: '',
      DISCORD_RELEASE_WEBHOOK_URL: env.DISCORD_RELEASE_WEBHOOK_URL + '?bad', GITHUB_TOKEN: '',
    }), (error: Error) => {
      for (const name of ['RELEASE_VERSION', 'NEXUS_MOD_ID', 'NEXUS_API_KEY', 'DISCORD_RELEASE_WEBHOOK_URL', 'GITHUB_TOKEN']) {
        assert(error.message.includes(name))
      }
      assert.doesNotMatch(error.message, /fixture|4082/)
      return true
    })
  }
})

test('CLI errors contain only variable names', () => {
  const result = spawnSync(process.execPath, [fileURLToPath(new URL('./check.ts', import.meta.url))], {
    env: { ...env, RELEASE_VERSION: '', NEXUS_MOD_ID: '4082' }, encoding: 'utf8', timeout: 5000,
  })
  assert.equal(result.status, 1)
  assert.equal(result.stdout, '')
  assert.equal(result.stderr.trim(), 'Missing or invalid variables: RELEASE_VERSION, NEXUS_MOD_ID')
})

test('Nexus matches descriptions by game-scoped file ID when v3 omits them', async t => {
  const base = await serve(t, (req, res) => {
    if (req.url === '/v1/games/fallout76/mods/12/files.json') {
      res.end(JSON.stringify({ files: [{ file_id: 71, description: 'legacy' }] }))
    } else {
      res.end(JSON.stringify({ data: { versions: [{ ...current, game_scoped_id: '71', description: undefined }] } }))
    }
  })
  assert.equal((await plan(settings, base))['linux-deb'].description, 'legacy')
})

const current = { category: 'main', version: '0.9.0', position: '2', description: ' current ' }

test('Nexus prefers current descriptions, skips existing versions and blocks Old files', async t => {
  const versions = [current, { ...current, position: '3', category: 'archived', description: 'older' }]
  const base = await serve(t, (req, res) => {
    assert.equal(req.headers.apikey, settings.apiKey)
    const group = req.url?.includes('/21/') ? [{ ...current, version: settings.version }] : versions
    res.end(JSON.stringify({ data: { versions: group } }))
  })
  assert.deepEqual(await plan(settings, base), { 'linux-deb': { file_id: '22', description: ' current ' } })
  versions.push({ ...current, position: '4', description: 'x'.repeat(256) })
  await assert.rejects(plan(settings, base), /oversized/)
  versions.push({ ...current, category: 'old_version' })
  await assert.rejects(plan(settings, base), /Old files/)
})

test('dry run verifies every byte and receipt, publication skips a public release', async t => {
  const version = settings.version
  const kinds = [...platforms, ...platforms.map(p => 'nexus-' + p), 'website-windows-setup',
    'website-windows-portable', 'website-linux', 'bridge-mod', 'install-ps1', 'install-sh', 'uninstall-sh']
  const files = kinds.map(kind => ({
    kind, name: kind, size: kind.length, sha256: createHash('sha256').update(kind).digest('hex'),
    url: 'https://github.com/owner/repo/releases/download/v1.0.0/' + kind,
  }))
  const content: Record<string, string> = Object.fromEntries(kinds.map(k => [k, k]))
  content['index.json'] = JSON.stringify({ version, files })
  content['SHA256SUMS.txt'] = files.map(f => f.sha256 + '  ' + f.name).join('\n')
  for (const gate of ['signing', 'launch', 'scan']) {
    content['receipt-' + gate + '.json'] = JSON.stringify({
      version, files: files.slice(0, gate === 'launch' ? 4 : 2).map(f => ({ ...f, result: 'passed' })),
    })
  }
  const assets = Object.entries(content).map(([name, bytes], id) => ({
    id, name, size: bytes.length, browser_download_url: 'untagged',
  }))
  const release = { id: 1, assets, draft: true, tag_name: 'v1.0.0', body: 'fix(chat): clear history' }
  let writes = 0
  const base = await serve(t, (req, res) => {
    const path = req.url || ''
    if (req.method === 'PATCH') {
      writes++
      release.draft = false
      files.forEach((file, i) => { assets[i].browser_download_url = file.url })
      res.end(JSON.stringify(release))
      return
    }
    assert.equal(req.method, 'GET')
    if (path.includes('/assets/')) res.end(content[assets[Number(path.split('/').pop())].name])
    else if (path.startsWith('/repos/')) res.end(JSON.stringify([release]))
    else if (path.startsWith('/v3/')) res.end(JSON.stringify({ data: { versions: [current] } }))
    else res.end('{"id":"1"}')
  })
  const log = t.mock.method(console, 'log', () => {})
  const notes = release.body
  release.body = '  '
  await assert.rejects(check(settings, base), /empty release notes/)
  release.body = notes
  const snapshot = await check(settings, base)
  assert.doesNotMatch(JSON.stringify(log.mock.calls.map(c => c.arguments)), /fixture/)
  assert.equal(writes, 0)
  content['install-sh'] = 'x'.repeat('install-sh'.length)
  await assert.rejects(check(settings, base), /SHA-256 mismatch/)
  content['install-sh'] = 'install-sh'
  const receipt = content['receipt-launch.json']
  content['receipt-launch.json'] = receipt.replace('passed', 'failed')
  await assert.rejects(check(settings, base), /launch receipt/)
  content['receipt-launch.json'] = receipt
  const live = { ...settings, dry: false }
  await assert.rejects(publish(live, 'stale', base), /changed draft/)
  assert.equal(await publish(live, snapshot, base), true)
  assert.equal(await publish(live, snapshot, base), false)
  assert.equal(writes, 1)
})

test('Discord cuts at a full line, restricts mentions and retries only known failures', async t => {
  const links = Object.fromEntries(platforms.map(k => [k, 'https://example.org/' + k]))
  const payload = message(settings, '@everyone\n' + 'x'.repeat(3991), 'release', links)
  assert.equal(payload.embeds[0].description, '@everyone')
  assert.deepEqual(payload.allowed_mentions, { parse: [], roles: [] })
  const role = '12345678901234567'
  const silent = message({ ...settings, role, silent: true }, 'notes', 'release', links)
  assert.equal(silent.flags, 4096)
  assert.deepEqual(silent.allowed_mentions, { parse: [], roles: [role] })
  assert.throws(() => message(settings, 'notes', 'release', { ...links, 'linux-deb': 'x'.repeat(1024) }))
  let attempts = 0
  const base = await serve(t, (req, res) => {
    assert.equal(req.url, '/?wait=true')
    assert.equal(req.method, 'POST')
    attempts++
    if (attempts === 1) res.writeHead(429).end('{"retry_after":0.01}')
    else if (attempts === 2) res.end('{"id":"123"}')
    else req.socket.destroy()
  })
  assert.equal(await post(base, payload), '123')
  await assert.rejects(post(base, payload), /response lost/)
  assert.equal(attempts, 3)
})
