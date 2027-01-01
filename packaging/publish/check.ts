import { createHash } from 'node:crypto'
import { mkdir, writeFile } from 'node:fs/promises'
import { config, request, output, PublishError, run, type Settings } from './config.ts'
import { message } from './message.ts'
import { packages, plan } from './nexus.ts'

type Asset = { id: number, name: string, size: number, browser_download_url: string }
type Release = {
  id: number, tag_name: string, target_commitish: string, draft: boolean, prerelease: boolean,
  body: string, html_url: string, assets: Asset[]
}
type Entry = { kind: string, name: string, size: number, sha256: string, url: string }
type Index = { version: string, files: Entry[] }

const windows = packages.filter(kind => kind.startsWith('windows-'))
const linux = packages.filter(kind => kind.startsWith('linux-'))
const extras = ['install-sh', 'uninstall-sh']
const hash = (bytes: string | Uint8Array) => createHash('sha256').update(bytes).digest('hex')

export async function releaseData(settings: Settings, base = 'https://api.github.com') {
  const repository = base + '/repos/' + settings.repository
  const root = repository + '/releases'
  const headers = { Authorization: 'Bearer ' + settings.token }
  async function findRelease() {
    const matches: Release[] = []
    for (let page = 1; ; page++) {
      const response = await request(root + '?per_page=100&page=' + page, { headers })
      if (!response.ok) throw new PublishError('Cannot list GitHub releases')
      const releases: Release[] = await response.json()
      matches.push(...releases.filter(r => r.tag_name === 'v' + settings.version))
      if (releases.length < 100) break
    }
    if (!matches.length) throw new PublishError('Release not found')
    if (matches.length > 1) throw new PublishError('Multiple releases for the same tag')
    return matches[0]
  }
  const release = await findRelease()
  if (release.prerelease || !release.body?.trim() || release.body.startsWith('Write the release notes here.')) throw new PublishError('Prerelease or empty release notes')
  if (release.draft) {
    const ref = 'tags/' + release.tag_name
    const tag = await request(repository + '/git/ref/' + ref, { headers })
    if (!tag.ok && tag.status !== 404) throw new PublishError('Cannot read the release tag')
    if (tag.ok) {
      const { object }: { object: { type: string, sha: string } } = await tag.json()
      let sha = object.type === 'commit' ? object.sha : undefined
      if (object.type === 'tag') {
        const commit = await request(repository + '/commits/' + ref, { headers })
        if (!commit.ok) throw new PublishError('Cannot resolve the release tag to a commit')
        sha = (await commit.json()).sha
      }
      if (!sha || sha !== release.target_commitish) {
        throw new PublishError('Release tag points to a different commit than the draft')
      }
    }
  }
  const assets = new Map(release.assets.map(a => [a.name, a]))
  async function download(name: string) {
    const asset = assets.get(name)
    if (!asset || !Number.isSafeInteger(asset.id)) throw new PublishError('Missing release asset')
    const response = await request(root + '/assets/' + asset.id, {
      headers: { ...headers, Accept: 'application/octet-stream' },
    })
    if (!response.ok) throw new PublishError('Asset download failed')
    const bytes = Buffer.from(await response.arrayBuffer())
    if (bytes.length !== asset.size) throw new PublishError('Asset size mismatch')
    return bytes
  }
  const index: Index = JSON.parse((await download('index.json')).toString())
  const files = new Map(index.files.map(file => [file.kind, file]))
  const released = [windows, linux].filter(kinds => kinds.some(kind => files.has(kind))).flat()
  const kinds = [...released, ...extras]
  if (index.version !== settings.version || !released.length || index.files.length !== kinds.length ||
      kinds.some(kind => !files.has(kind)) || new Set(index.files.map(f => f.name)).size !== kinds.length) {
    throw new PublishError('Invalid release index')
  }
  const links: Record<string, string> = {}
  const prefix = 'https://github.com/' + settings.repository + '/releases/download/' + release.tag_name + '/'
  for (const file of index.files) {
    const asset = assets.get(file.name)
    if (!asset || asset.size !== file.size || file.size <= 0 || file.url !== prefix + file.name ||
        (!release.draft && decodeURI(asset.browser_download_url) !== file.url) ||
        /(?:^|[._ -])dev(?:[._ -]|$)/i.test(file.name) || !/^[a-f0-9]{64}$/.test(file.sha256)) {
      throw new PublishError('Invalid asset metadata for ' + file.kind)
    }
    links[file.kind] = asset.browser_download_url
  }
  const snapshot = hash(JSON.stringify([
    release.id, release.tag_name, release.draft, release.target_commitish, release.body,
    release.assets.map(a => [a.id, a.name, a.size]), index,
  ]))
  return { release, download, files, released, links, snapshot, root }
}

type Data = Awaited<ReturnType<typeof releaseData>>

async function receipts(data: Data, version: string) {
  const signed = data.released.filter(kind => windows.includes(kind))
  const gates = signed.length ? ['launch', 'scan', 'signing'] : ['launch', 'scan']
  for (const gate of gates) {
    const bytes = await data.download('receipt-' + gate + '.json')
    const receipt: { version: string, files: { kind: string, sha256: string, result: string }[] } =
      JSON.parse(bytes.toString())
    const required = gate === 'signing' ? signed : data.released
    if (receipt.version !== version ||
        required.some(kind => !receipt.files.some(f => f.kind === kind)) ||
        receipt.files.some(f => f.result !== 'passed' || !data.files.has(f.kind) ||
          data.files.get(f.kind)?.sha256 !== f.sha256)) {
      throw new PublishError('Invalid ' + gate + ' receipt')
    }
  }
  return gates.map(gate => 'receipt-' + gate + '.json')
}

async function verify(data: Data, settings: Settings, stage = false) {
  const names = new Set(['index.json', ...await receipts(data, settings.version)])
  if (stage) await mkdir('verified', { recursive: true })
  const sums = new Map<string, string>()
  for (const file of data.files.values()) {
    const bytes = await data.download(file.name)
    if (hash(bytes) !== file.sha256) throw new PublishError('SHA-256 mismatch for ' + file.kind)
    names.add(file.name)
    sums.set(file.name, file.sha256)
    if (stage && data.released.some(kind => kind === file.kind)) await writeFile('verified/' + file.name, bytes)
  }
  const lines = (await data.download('SHA256SUMS.txt')).toString().trim().split(/\r?\n/)
  for (const line of lines) {
    const match = /^([a-f0-9]{64}) [ *](.+)$/.exec(line)
    if (!match || sums.get(match[2]) !== match[1]) throw new PublishError('Invalid checksum list')
    sums.delete(match[2])
  }
  if (sums.size) throw new PublishError('Incomplete checksum list')
  names.add('SHA256SUMS.txt')
  if (data.release.assets.length !== names.size || data.release.assets.some(a => !names.has(a.name))) {
    throw new PublishError('Unexpected release assets')
  }
}

export async function check(settings: Settings, local?: string, stage = false) {
  const data = await releaseData(settings, local)
  await verify(data, settings, stage)
  if (settings.githubOnly) {
    console.log(settings.dry ? 'Dry run' : 'Verified', settings.version, 'for GitHub only')
    return data.snapshot
  }
  message(settings, data.release.body, data.release.html_url,
    Object.fromEntries([...data.files].map(([kind, file]) => [kind, file.url])))
  const uploads = await plan(settings, data.released, local)
  if (settings.webhook) {
    const webhook = await request(local || settings.webhook, { redirect: 'error' })
    if (!webhook.ok || !(await webhook.json()).id) throw new PublishError('Invalid Discord webhook')
  }
  console.log(settings.dry ? 'Dry run' : 'Verified', settings.version)
  console.log('Nexus uploads:', Object.keys(uploads).join(', ') || 'none')
  if (!data.release.draft) console.log('Already public, skip publication and announcement')
  else console.log(settings.webhook ? 'Publish and announce on Discord' : 'Publish without an announcement')
  return data.snapshot
}

export async function publish(settings: Settings, snapshot: string, local?: string) {
  const data = await releaseData(settings, local)
  if (!data.release.draft) return false
  if (settings.dry || snapshot !== data.snapshot) throw new PublishError('Dry run or changed draft')
  const endpoint = data.root + '/' + data.release.id
  const headers = { Authorization: 'Bearer ' + settings.token }
  try {
    const response = await request(endpoint, {
      method: 'PATCH', headers: { ...headers, 'Content-Type': 'application/json' },
      body: JSON.stringify({
        draft: false,
        // GitHub gives a draft a name without a version if a change leaves these out.
        tag_name: data.release.tag_name, target_commitish: data.release.target_commitish,
        // The command-line installers of both platforms read the latest release.
        make_latest: String(data.released.length === packages.length),
      }),
      redirect: 'error',
    })
    const published: Release | null = response.ok ? await response.json() : null
    if (published?.draft !== false || published.tag_name !== data.release.tag_name) throw new PublishError('Publication failed')
  } catch {
    const response = await request(endpoint, { headers, redirect: 'error' })
    if (!response.ok) throw new PublishError('Cannot confirm publication')
    const release: Release = await response.json()
    if (release.id !== data.release.id || release.tag_name !== data.release.tag_name ||
        release.prerelease || release.draft !== false) throw new PublishError('Publication failed')
  }
  return true
}

if (import.meta.main) await run(async () => {
  if (process.argv[2] === 'recheck') {
    const data = await releaseData(config('github'))
    if (data.snapshot !== process.argv[3]) throw new PublishError('Changed release before Nexus upload')
  } else if (process.argv[2] === 'publish') {
    output('published', await publish(config('github'), process.argv[3]))
  } else {
    const settings = config('check')
    output('snapshot', await check(settings, undefined, !settings.dry && process.argv[2] === 'stage'))
  }
})
