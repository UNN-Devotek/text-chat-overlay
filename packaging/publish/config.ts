import { appendFileSync } from 'node:fs'

type Job = 'check' | 'nexus' | 'github' | 'discord'

export const groupVariables = {
  'windows-setup': 'NEXUS_MOD_FILE_ID_WINDOWS',
  'windows-portable': 'NEXUS_MOD_FILE_ID_WINDOWS_PORTABLE',
  'linux-appimage': 'NEXUS_MOD_FILE_ID_LINUX',
  'linux-deb': 'NEXUS_MOD_FILE_ID_LINUX_DEB',
} as const

export class PublishError extends Error {}

export function config(job: Job, env = process.env) {
  const invalid = new Set<string>()
  function read(name: string, pattern: RegExp, required = true, fallback = '') {
    const value = env[name] || fallback
    if ((required || value) && !pattern.test(value)) invalid.add(name)
    return value
  }
  const github = job !== 'nexus'
  const flag = (name: string, fallback = 'false') =>
    read(name, /^(true|false)$/, true, fallback) === 'true'
  const githubOnly = flag('GITHUB_ONLY')
  const nexus = !githubOnly && job !== 'github' && job !== 'discord'
  const discord = !githubOnly && job !== 'github' && job !== 'nexus'
  const skip = flag('NEXUS_SKIP_WINDOWS')
  const id = /^[1-9]\d*$/
  const groups = Object.fromEntries(Object.entries(groupVariables).map(([kind, name]) =>
    [kind, read(name, id, false)])) as Record<keyof typeof groupVariables, string>
  const key = /^[!-~]+$/
  const settings = {
    groups, skip, githubOnly,
    version: read('RELEASE_VERSION', /^(0|[1-9]\d*)(\.(0|[1-9]\d*)){2}$/),
    dry: flag('PUBLISH_DRY_RUN', 'true'),
    silent: flag('DISCORD_SILENT'),
    domain: read('NEXUS_GAME_DOMAIN', /^fallout76$/, nexus || discord),
    mod: read('NEXUS_MOD_ID', /^(?!4082$)[1-9]\d*$/, nexus || discord),
    role: read('DISCORD_RELEASE_ROLE_ID', /^\d{17,20}$/, false),
    webhook: read('DISCORD_RELEASE_WEBHOOK_URL', /^https:\/\/discord\.com\/api\/webhooks\/[1-9]\d*\/[\w-]+$/, discord),
    repository: read('GITHUB_REPOSITORY', /^[\w-]+\/[\w.-]+$/, github),
    token: read('GITHUB_TOKEN', key, github),
    apiKey: read('NEXUS_API_KEY', key, nexus),
  }
  if (invalid.size) throw new PublishError('Missing or invalid variables: ' + [...invalid].join(', '))
  return settings
}

export type Settings = ReturnType<typeof config>

export function request(url: string, options: RequestInit) {
  return fetch(url, { ...options, signal: AbortSignal.timeout(60_000) })
}

export function output(name: string, value: unknown) {
  if (process.env.GITHUB_OUTPUT) {
    appendFileSync(process.env.GITHUB_OUTPUT, name + '=' + JSON.stringify(value) + '\n')
  }
}

export async function run(task: () => Promise<void>) {
  try {
    await task()
  } catch (error) {
    console.error(error instanceof PublishError ? error.message : 'Publishing request or data validation failed')
    process.exitCode = 1
  }
}
