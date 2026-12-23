import { PublishError, type Settings } from './config.ts'
import { platforms } from './nexus.ts'

export function message(settings: Settings, notes: string, url: string, links: Record<string, string>) {
  const labels = ['Windows setup', 'Windows portable', 'AppImage', 'Debian package']
  const downloads = platforms.map((kind, i) => '[' + labels[i] + '](' + links[kind] + ')').join('\n')
  if (downloads.length > 1024) throw new PublishError('Download field exceeds 1024 characters')
  const text = notes.trim().replaceAll('\r\n', '\n')
  const description = text.length <= 4000 ? text : text.slice(0, Math.max(0, text.lastIndexOf('\n', 4000)))
  if (!description) throw new PublishError('No complete release note within 4000 characters')
  return {
    content: settings.role ? '<@&' + settings.role + '>' : undefined,
    allowed_mentions: { parse: [], roles: settings.role ? [settings.role] : [] },
    flags: settings.silent ? 4096 : undefined,
    embeds: [{
      title: 'Text Chat Overlay ' + settings.version, url, description,
      fields: [
        { name: 'Download', value: downloads },
        { name: 'Nexus Mods', value: 'https://www.nexusmods.com/' + settings.domain + '/mods/' +
          settings.mod + '\nDownload from Nexus Mods first to endorse the overlay.' },
      ],
    }],
  }
}
