import { existsSync } from 'node:fs'
import { config, request, output, PublishError, run, type Settings } from './config.ts'

export const packages = ['windows-setup', 'windows-portable', 'linux-appimage', 'linux-deb'] as const
export type Package = typeof packages[number]

type Version = {
  version: string
  category: string
  position: string
  game_scoped_id: string
  description?: string | null
}

export async function plan(settings: Settings, released: readonly Package[], base = 'https://api.nexusmods.com') {
  const headers = { apikey: settings.apiKey }
  let descriptions: Map<string, string> | undefined
  const uploads: Record<string, { file_id: string, description: string }> = {}
  for (const kind of released) {
    if (settings.skip && kind.startsWith('windows')) continue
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
    if (!versions.some(v => !archived(v) && v.version === settings.version)) {
      uploads[kind] = { file_id, description }
    }
  }
  return uploads
}

if (import.meta.main) await run(async () => {
  output('uploads', await plan(config('nexus'), packages.filter(kind => existsSync('verified/zip-' + kind + '.zip'))))
})
