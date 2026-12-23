import { setTimeout as sleep } from 'node:timers/promises'
import { config, PublishError, run, type Settings } from './config.ts'
import { releaseData } from './check.ts'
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

export async function post(webhook: string, payload: ReturnType<typeof message>) {
  for (let attempt = 0; ; attempt++) {
    const response = await fetch(webhook + '?wait=true', {
      method: 'POST', headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify(payload), redirect: 'error',
    }).catch(() => { throw new PublishError('Discord response lost. Check the channel before retrying.') })
    if (response.ok) {
      const { id } = await response.json()
      if (typeof id !== 'string' || !/^\d+$/.test(id)) throw new PublishError('Missing Discord message ID')
      return id
    }
    if (attempt === 5 || (response.status !== 429 && response.status < 500)) {
      throw new PublishError('Discord returned HTTP ' + response.status)
    }
    const seconds = response.status === 429 ? (await response.json()).retry_after : 2 ** attempt
    if (!Number.isFinite(seconds) || seconds < 0 || seconds > 2147483) throw new PublishError('Invalid retry delay')
    await sleep(seconds * 1000)
  }
}

if (import.meta.main) await run(async () => {
  const settings = config('discord')
  const { release, links } = await releaseData(settings)
  if (release.draft || settings.dry) throw new PublishError('Cannot announce a draft or dry run')
  console.log('Discord message ID:', await post(settings.webhook, message(settings, release.body, release.html_url, links)))
})
