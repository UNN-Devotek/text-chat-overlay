import { setTimeout as sleep } from 'node:timers/promises'
import { config, request, PublishError, run, type Settings } from './config.ts'
import { releaseData } from './check.ts'
import { message } from './message.ts'

export async function post(webhook: string, payload: ReturnType<typeof message>) {
  for (let attempt = 0; ; attempt++) {
    const response = await request(webhook + '?wait=true', {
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
    const delay = response.status === 429 ? (await response.json().catch(() => null))?.retry_after : null
    const seconds = delay ?? 2 ** attempt
    if (!Number.isFinite(seconds) || seconds < 0 || seconds > 30) throw new PublishError('Invalid retry delay')
    await sleep(seconds * 1000)
  }
}

export async function announce(settings: Settings, local?: string) {
  const { release, links } = await releaseData(settings, local)
  if (release.draft || settings.dry) throw new PublishError('Cannot announce a draft or dry run')
  return post(local || settings.webhook, message(settings, release.body, release.html_url, links))
}

if (import.meta.main) await run(async () => {
  const settings = config('discord')
  if (settings.webhook) console.log('Discord message ID:', await announce(settings))
  else console.log('No webhook, no announcement')
})
