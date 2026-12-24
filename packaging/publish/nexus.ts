import { existsSync } from 'node:fs'
import { config, groupVariables, request, output, PublishError, run, type Settings } from './config.ts'

export type Package = keyof typeof groupVariables
export const packages = Object.keys(groupVariables) as Package[]

type Version = {
  version: string
  category: string
  position: string
  game_scoped_id: string
  description?: string | null
}

export async function plan(settings: Settings, released: readonly Package[], base = 'https://api.nexusmods.com') {
  const selected = released.filter(kind => !settings.skip || !kind.startsWith('windows'))
  const missing = selected.filter(kind => !settings.groups[kind]).map(kind => groupVariables[kind])
  if (missing.length) throw new PublishError('Missing variables: ' + missing.join(', '))
  if (new Set(selected.map(kind => settings.groups[kind])).size !== selected.length) {
    throw new PublishError('Each selected Nexus package needs a distinct file group')
  }
  const headers = { apikey: settings.apiKey }
  let descriptions: Map<string, string> | undefined
  const uploads: Record<string, { file_id: string, description: string }> = {}
  for (const kind of selected) {
    const file_id = settings.groups[kind]
    const response = await request(base + '/v3/mod-files/' + file_id + '/versions', {
      headers, redirect: 'error',
    })
    if (!response.ok) throw new PublishError('Cannot read Nexus group for ' + kind)
    const { data }: { data: { versions: Version[] } } = await response.json()
    if (data.versions.some(v => v.category === 'old_version')) {
      throw new PublishError('Archive Old files before publishing ' + kind)
    }
    const versions = data.versions.filter(v => v.category !== 'removed')
    const archived = (v: Version) => Number(v.category === 'archived')
    if (versions.some(v => !archived(v) && v.version === settings.version)) continue
    versions.sort((a, b) => archived(a) - archived(b) || Number(b.position) - Number(a.position))
    if (!descriptions && versions.some(v => v.description === undefined)) {
      const path = '/v1/games/' + settings.domain + '/mods/' + settings.mod + '/files.json'
      const listing = await request(base + path, { headers, redirect: 'error' })
      if (!listing.ok) throw new PublishError('Cannot read Nexus descriptions')
      const { files }: { files: { file_id: number, description: string }[] } = await listing.json()
      descriptions = new Map(files.map(f => [String(f.file_id), f.description]))
    }
    const description = versions.map(v => v.description === undefined
      ? descriptions?.get(v.game_scoped_id) : v.description).find(text => text?.trim())
    if (!description || description.length > 255) {
      throw new PublishError('Missing or oversized Nexus description for ' + kind)
    }
    uploads[kind] = { file_id, description }
  }
  return uploads
}

if (import.meta.main) await run(async () => {
  output('uploads', await plan(config('nexus'), packages.filter(kind => existsSync('verified/zip-' + kind + '.zip'))))
})
