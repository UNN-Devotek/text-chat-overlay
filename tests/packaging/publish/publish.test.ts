import assert from 'node:assert/strict'
import { spawnSync } from 'node:child_process'
import { createHash } from 'node:crypto'
import { fileURLToPath } from 'node:url'
import { createServer, type RequestListener } from 'node:http'
import { test, type TestContext } from 'node:test'
import { config } from '../../../packaging/publish/config.ts'
import { check, publish } from '../../../packaging/publish/check.ts'
import { announce, post } from '../../../packaging/publish/discord.ts'
import { message } from '../../../packaging/publish/message.ts'
import { packages, plan } from '../../../packaging/publish/nexus.ts'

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
  const result = spawnSync(process.execPath, [fileURLToPath(new URL('../../../packaging/publish/check.ts', import.meta.url))], {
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
  assert.equal((await plan(settings, packages, base))['linux-deb'].description, 'legacy')
})

const current = { category: 'main', version: '0.9.0', position: '2', description: ' current ' }

test('Nexus prefers current descriptions, skips existing versions and blocks Old files', async t => {
  const versions = [current, { ...current, position: '3', category: 'archived', description: 'older' }]
  const base = await serve(t, (req, res) => {
    assert.equal(req.headers.apikey, settings.apiKey)
    const group = req.url?.includes('/21/') ? [{ ...current, version: settings.version, description: null }] : versions
    res.end(JSON.stringify({ data: { versions: group } }))
  })
  assert.deepEqual(await plan(settings, packages, base), { 'linux-deb': { file_id: '22', description: ' current ' } })
  versions.push({ ...current, position: '4', description: 'x'.repeat(256) })
  await assert.rejects(plan(settings, packages, base), /oversized/)
  versions.push({ ...current, category: 'old_version' })
  await assert.rejects(plan(settings, packages, base), /Old files/)
})

test('Nexus validates all selected groups before making requests', async t => {
  let requests = 0
  const base = await serve(t, (_, res) => { requests++; res.writeHead(500).end() })
  const windows = packages.filter(kind => kind.startsWith('windows'))
  await assert.rejects(plan({ ...settings, skip: false }, windows, base),
    /NEXUS_MOD_FILE_ID_WINDOWS, NEXUS_MOD_FILE_ID_WINDOWS_PORTABLE/)
  const duplicate = { ...settings, groups: { ...settings.groups, 'linux-deb': '21' } }
  await assert.rejects(plan(duplicate, packages, base), /distinct file group/)
  assert.equal(requests, 0)
})

test('Nexus skips the Linux packages without a file group', async t => {
  const base = await serve(t, (_, res) => res.end(JSON.stringify({ data: { versions: [current] } })))
  const windows = config('check', { ...env, NEXUS_SKIP_WINDOWS: 'false', NEXUS_MOD_FILE_ID_LINUX: '', NEXUS_MOD_FILE_ID_LINUX_DEB: '',
    NEXUS_MOD_FILE_ID_WINDOWS: '19', NEXUS_MOD_FILE_ID_WINDOWS_PORTABLE: '20' })
  assert.deepEqual(Object.keys(await plan(windows, packages, base)), ['windows-setup', 'windows-portable'])
})

async function fixture(t: TestContext, released: readonly string[] = packages) {
  const version = settings.version
  const kinds = [...released, 'install-sh', 'uninstall-sh']
  const files = kinds.map(kind => ({
    kind, name: kind, size: kind.length, sha256: createHash('sha256').update(kind).digest('hex'),
    url: 'https://github.com/owner/repo/releases/download/v1.0.0/' + kind,
  }))
  const content: Record<string, string> = Object.fromEntries(kinds.map(k => [k, k]))
  content['index.json'] = JSON.stringify({ version, files })
  content['SHA256SUMS.txt'] = files.map(f => f.sha256 + '  ' + f.name).join('\n')
  const signed = released.filter(kind => kind.startsWith('windows'))
  for (const gate of signed.length ? ['signing', 'launch', 'scan'] : ['launch', 'scan']) {
    const required = gate === 'signing' ? signed : released
    content['receipt-' + gate + '.json'] = JSON.stringify({
      version, files: files.filter(f => required.includes(f.kind)).map(f => ({ ...f, result: 'passed' })),
    })
  }
  const assets = Object.entries(content).map(([name, bytes], id) => ({
    id, name, size: bytes.length, browser_download_url: 'untagged',
  }))
  const release = { id: 1, assets, draft: true, prerelease: false, tag_name: 'v1.0.0',
    target_commitish: 'a'.repeat(40), body: 'fix(chat): clear history' }
  const state = { writes: 0, duplicate: false, patch: 'success', latest: '', tag: '', annotated: false }
  const base = await serve(t, (req, res) => {
    const path = req.url || ''
    if (req.method === 'PATCH') {
      state.writes++
      if (state.patch === 'failed') return void res.writeHead(500).end()
      release.draft = false
      files.forEach((file, i) => { assets[i].browser_download_url = file.url })
      req.on('data', body => {
        const change = JSON.parse(body)
        state.latest = change.make_latest
        release.tag_name = change.tag_name ?? 'untagged-1'
      })
      req.on('end', () => state.patch === 'lost' ? void req.socket.destroy() : res.end(JSON.stringify(release)))
      return
    }
    if (req.method === 'POST') return void res.end('{"id":"42"}')
    assert.equal(req.method, 'GET')
    if (path.includes('/assets/')) {
      const asset = assets.find(a => a.id === Number(path.split('/').pop()))
      assert(asset)
      res.end(content[asset.name])
    } else if (path.endsWith('/git/ref/tags/v1.0.0')) {
      if (state.tag) res.end(JSON.stringify({ object: state.annotated ? { type: 'tag', sha: 'c'.repeat(40) }
        : { type: 'commit', sha: state.tag } }))
      else res.writeHead(404).end()
    } else if (path.endsWith('/commits/tags/v1.0.0')) {
      res.end(JSON.stringify({ sha: state.tag }))
    } else if (path.endsWith('/releases/1')) res.end(JSON.stringify(release))
    else if (state.duplicate && path.endsWith('page=1')) {
      res.end(JSON.stringify([release, ...Array(99).fill({ tag_name: 'other' })]))
    } else if (path.startsWith('/repos/')) res.end(JSON.stringify([release]))
    else if (path.startsWith('/v3/')) res.end(JSON.stringify({ data: { versions: [current] } }))
    else res.end('{"id":"1"}')
  })
  const log = t.mock.method(console, 'log', () => {})
  function replace(name: string, bytes: string) {
    content[name] = bytes
    const asset = assets.find(a => a.name === name)
    assert(asset)
    asset.size = bytes.length
  }
  return { base, state, release, files, assets, content, replace, log }
}

test('dry run verifies every byte and receipt, publication skips a public release', async t => {
  const { base, release, state, content, log } = await fixture(t)
  const notes = release.body
  release.body = '  '
  await assert.rejects(check(settings, base), /empty release notes/)
  release.body = 'Write the release notes here.\n\n## Download'
  await assert.rejects(check(settings, base), /empty release notes/)
  release.body = notes
  const snapshot = await check(settings, base)
  assert.doesNotMatch(JSON.stringify(log.mock.calls.map(c => c.arguments)), /fixture/)
  assert.equal(state.writes, 0)
  content['install-sh'] = 'x'.repeat('install-sh'.length)
  await assert.rejects(check(settings, base), /SHA-256 mismatch/)
  content['install-sh'] = 'install-sh'
  const receipt = content['receipt-launch.json']
  content['receipt-launch.json'] = receipt.replace('passed', 'failed')
  await assert.rejects(check(settings, base), /launch receipt/)
  content['receipt-launch.json'] = receipt
  await assert.rejects(publish(live, 'stale', base), /changed draft/)
  assert.equal(await publish(live, snapshot, base), true)
  assert.equal(await publish(live, snapshot, base), false)
  assert.equal(state.writes, 1)
  assert.equal(state.latest, 'true')
})

test('an existing Prod tag must point to the draft commit', async t => {
  const { base, release, state } = await fixture(t)
  state.tag = release.target_commitish
  const snapshot = await check(settings, base)
  state.annotated = true
  assert.equal(await check(settings, base), snapshot)
  state.tag = 'b'.repeat(40)
  await assert.rejects(check(settings, base), /tag points to a different commit/)
  await assert.rejects(publish(live, snapshot, base), /tag points to a different commit/)
  assert.equal(state.writes, 0)
})

for (const platform of ['windows', 'linux']) {
  test('a release of ' + platform + ' alone passes and does not become the latest', async t => {
    const released = packages.filter(kind => kind.startsWith(platform))
    const { base, state, log } = await fixture(t, released)
    const nexus = config('check', platform === 'windows' ? {
      ...env, NEXUS_SKIP_WINDOWS: 'false', NEXUS_MOD_FILE_ID_LINUX: '', NEXUS_MOD_FILE_ID_LINUX_DEB: '',
      NEXUS_MOD_FILE_ID_WINDOWS: '19', NEXUS_MOD_FILE_ID_WINDOWS_PORTABLE: '20',
    } : { ...env, NEXUS_SKIP_WINDOWS: 'false' })
    const snapshot = await check(nexus, base)
    assert.deepEqual(log.mock.calls[1].arguments, ['Nexus uploads:', released.join(', ')])
    assert.equal(await publish(live, snapshot, base), true)
    assert.equal(state.latest, 'false')
  })
}

test('Discord cuts at a full line, restricts mentions and retries only known failures', async t => {
  const links = Object.fromEntries(packages.map(k => [k, 'https://example.org/' + k]))
  const payload = message(settings, '@everyone\n' + 'x'.repeat(3991), 'release', links)
  assert.equal(payload.embeds[0].description, '@everyone')
  assert.equal(message(settings, 'notes\n\n## Download\n\nfiles', 'release', links).embeds[0].description, 'notes')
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

type Fixture = Awaited<ReturnType<typeof fixture>>
const invalid: [string, (f: Fixture) => void, RegExp][] = [
  ['bare tag', f => { f.release.tag_name = settings.version }, /not found/],
  ['duplicate tag on next page', f => { f.state.duplicate = true }, /Multiple releases/],
  ['prerelease', f => { f.release.prerelease = true }, /Prerelease/],
  ['unusable notes', f => { f.release.body = 'x'.repeat(4001) }, /No complete release note/],
  ['unexpected asset', f => { f.assets.push({ ...f.assets[0], id: 50, name: 'extra' }) }, /Unexpected release assets/],
  ['missing sums', f => { f.assets.splice(f.assets.findIndex(a => a.name === 'SHA256SUMS.txt'), 1) }, /Missing release asset/],
  ['half a platform', f => {
    f.files.splice(f.files.findIndex(file => file.kind === 'linux-deb'), 1)
    f.replace('index.json', JSON.stringify({ version: settings.version, files: f.files }))
  }, /Invalid release index/],
  ['wrong index URL', f => {
    f.files[0].url += 'wrong'
    f.replace('index.json', JSON.stringify({ version: settings.version, files: f.files }))
  }, /Invalid asset metadata/],
  ['Dev filename', f => {
    const file = f.files[0]
    file.name += '-Dev.exe'
    f.assets[0].name = file.name
    file.url += '-Dev.exe'
    f.replace('index.json', JSON.stringify({ version: settings.version, files: f.files }))
  }, /Invalid asset metadata/],
]
for (const [name, change, error] of invalid) {
  test('check rejects ' + name, async t => {
    const f = await fixture(t)
    change(f)
    await assert.rejects(check(settings, f.base), error)
  })
}

for (const rule of ['hash', 'version', 'coverage']) {
  test('check enforces receipt ' + rule, async t => {
    const { base, content, replace } = await fixture(t)
    const name = 'receipt-launch.json'
    const receipt = JSON.parse(content[name])
    if (rule === 'hash') receipt.files[0].sha256 = '0'.repeat(64)
    if (rule === 'version') receipt.version = '0.0.1'
    if (rule === 'coverage') receipt.files.pop()
    replace(name, JSON.stringify(receipt))
    await assert.rejects(check(settings, base), /Invalid launch receipt/)
  })
}

test('a release for GitHub only needs neither Nexus Mods nor Discord', async t => {
  const { base, state } = await fixture(t)
  const { RELEASE_VERSION, GITHUB_REPOSITORY, GITHUB_TOKEN } = env
  const only = config('check', { RELEASE_VERSION, GITHUB_REPOSITORY, GITHUB_TOKEN, GITHUB_ONLY: 'true', PUBLISH_DRY_RUN: 'false' })
  assert.equal(await publish(only, await check(only, base), base), true)
  assert.equal(state.writes, 1)
})

test('dry run is the default', () => assert.equal(settings.dry, true))
const live = { ...settings, dry: false }
for (const action of ['publish dry run', 'announce draft']) {
  test('refuses to ' + action, async t => {
    const { base, state } = await fixture(t)
    const snapshot = await check(settings, base)
    if (action === 'publish dry run') await assert.rejects(publish({ ...settings, dry: true }, snapshot, base), /Dry run/)
    else await assert.rejects(announce(live, base), /Cannot announce a draft/)
    assert.equal(state.writes, 0)
  })
}

for (const patch of ['lost', 'failed']) {
  test('confirms publication by ID after PATCH response is ' + patch, async t => {
    const { base, state } = await fixture(t)
    state.patch = patch
    const result = publish(live, await check(settings, base), base)
    if (patch === 'lost') assert.equal(await result, true)
    else await assert.rejects(result, /Publication failed/)
    assert.equal(state.writes, 1)
  })
}

for (const category of ['archived', 'main']) {
  test('Nexus re-upload decision for ' + category, async t => {
    const versions = [{ ...current, version: settings.version, category }]
    const base = await serve(t, (_, res) => res.end(JSON.stringify({ data: { versions } })))
    assert.equal(Object.keys(await plan(settings, packages, base)).length, category === 'archived' ? 2 : 0)
  })
}

for (const [status, body, failures] of [[503, '', 1], [429, '', 1], [429, '{"retry_after":0}', 6]] as const) {
  test('Discord handles ' + failures + ' consecutive HTTP ' + status, async t => {
    let attempts = 0
    const base = await serve(t, (_, res) => {
      if (++attempts <= failures) res.writeHead(status).end(body)
      else res.end('{"id":"42"}')
    })
    const result = post(base, message(settings, 'notes', 'release', {}))
    if (failures === 6) await assert.rejects(result, /HTTP 429/)
    else assert.equal(await result, '42')
    assert.equal(attempts, Math.min(failures + 1, 6))
  })
}
