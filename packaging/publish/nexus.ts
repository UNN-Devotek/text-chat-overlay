import { readdirSync } from 'node:fs'
import { config, groupVariables, request, output, PublishError, run, type Settings } from './config.ts'

export const packages = ['windows-setup', 'windows-portable', 'linux-appimage', 'linux-deb'] as const
type Package = typeof packages[number]
type Upload = keyof typeof groupVariables

const descriptions: Record<Upload, string> = {
  'windows-setup': 'Installer for Windows. Run it to install or to update. It needs no administrator rights.',
  'windows-portable': 'One EXE for Windows without an installation. Run it from any folder on the same Windows account to keep your settings.',
  linux: 'For Linux and Steam Deck. Unpack the ZIP. Use the .deb on Debian and Ubuntu, and the AppImage on every other system.',
}

export async function plan(settings: Settings, released: readonly Package[], base = 'https://api.nexusmods.com') {
  // Nexus Mods refuses an AppImage and a Debian package, so both go into one ZIP.
  const kinds = new Set(released.map(kind => kind === 'linux-appimage' || kind === 'linux-deb' ? 'linux' : kind))
  const selected = [...kinds].filter(kind => kind === 'linux' || !settings.skip)
  const missing = selected.filter(kind => !settings.groups[kind]).map(kind => groupVariables[kind])
  if (missing.length) throw new PublishError('Missing variables: ' + missing.join(', '))
  if (new Set(selected.map(kind => settings.groups[kind])).size !== selected.length) {
    throw new PublishError('Each selected Nexus package needs a distinct file group')
  }
  const uploads: Record<string, { file_id: string, description: string }> = {}
  for (const kind of selected) {
    const file_id = settings.groups[kind]
    const response = await request(base + '/v3/mod-files/' + file_id + '/versions', {
      headers: { apikey: settings.apiKey }, redirect: 'error',
    })
    if (!response.ok) throw new PublishError('Cannot read Nexus group for ' + kind)
    const { data }: { data: { versions: { version: string, category: string }[] } } = await response.json()
    if (data.versions.some(v => v.category === 'old_version')) {
      throw new PublishError('Archive Old files before publishing ' + kind)
    }
    const published = data.versions.some(v =>
      v.version === settings.version && v.category !== 'removed' && v.category !== 'archived')
    if (!published) uploads[kind] = { file_id, description: descriptions[kind] }
  }
  return uploads
}

if (import.meta.main) await run(async () => {
  const endings = { 'windows-setup': 'Setup.exe', 'windows-portable': 'Portable.exe', 'linux-appimage': '.AppImage', 'linux-deb': '.deb' }
  const files = readdirSync('verified')
  output('uploads', await plan(config('nexus'), packages.filter(kind => files.some(name => name.endsWith(endings[kind])))))
})
