// Downloads the packages of the newest published releases of a channel, for the update tests.
import { execFileSync } from 'node:child_process'
import { mkdirSync } from 'node:fs'
import process from 'node:process'

const NEWEST = 5
const [channel, platform, folder] = process.argv.slice(2)
const wanted = { dev: /^v\d+\.\d+\.\d+-dev\.\d+$/, prod: /^v\d+\.\d+\.\d+$/ }[channel]
const system = { windows: '-Windows-', linux: '-Linux-' }[platform]
if (!wanted || !system || !folder) throw new Error('Usage: previous.mjs <dev|prod> <windows|linux> <folder>')

const gh = (...args) => execFileSync('gh', args, { encoding: 'utf8' })
const releases = JSON.parse(gh('api', 'repos/{owner}/{repo}/releases?per_page=100'))
  .filter(release => !release.draft && wanted.test(release.tag_name)
    && release.assets.some(({ name }) => name.includes(system)))
  .slice(0, NEWEST)
mkdirSync(folder, { recursive: true })
for (const { tag_name: tag } of releases) {
  // Releases up to 1.0.0-dev.4 have archives, later ones the packages.
  gh('release', 'download', tag, '--pattern', `*${system}*`, '--dir', `${folder}/${tag}`)
}
process.stdout.write(`Published ${channel} releases for ${platform}: ${releases.map(({ tag_name: tag }) => tag).join(', ') || 'none'}\n`)
