import { execFileSync } from 'node:child_process'
import { mkdirSync, readdirSync } from 'node:fs'
import { resolve, join } from 'node:path'
import process from 'node:process'
import prod from '../../src-tauri/tauri.prod.conf.json' with { type: 'json' }

const { productName: product, version } = prod
const [, , source, output] = process.argv
const entries = readdirSync(source, { withFileTypes: true })
function raw(pattern, expected) {
  const matches = entries.filter(entry => pattern.test(entry.name))
  if (matches.length !== 1 || !matches[0].isFile() || matches[0].name !== expected) {
    throw new Error(`Expected exactly one ${expected}, found ${matches.map(entry => entry.name)}`)
  }
  return { [expected]: join(source, expected) }
}

const setup = raw(/ Setup .*\.exe$/i, `${product} Setup ${version}.exe`)
const portable = raw(/ Portable .*\.exe$/i, `${product} Portable ${version}.exe`)
const image = raw(/\.AppImage$/i, `${product}-${version}.AppImage`)
const deb = raw(/\.deb$/i, `${product}-${version}.deb`)
const bridge = `TextChatServerBridge-${version}-prod.zip`
const bridgeFiles = raw(/^TextChatServerBridge-.*\.zip$/i, bridge)
execFileSync('python3', ['-B', '-c',
  'import sys, package; package.validate_zip(sys.argv[1], "prod")', resolve(bridgeFiles[bridge]),
], { cwd: join(import.meta.dirname, '../../bridge-mod') })
const rule = 'text-chat-overlay-keepabove.kwinrule'
const linux = { ...image, [rule]: join('packaging/linux', rule) }

mkdirSync(output, { recursive: true })
function archive(name, files, guide, folder = '') {
  const payload = {
    ...files,
    [`Optional Server Bridge/${bridge}`]: bridgeFiles[bridge],
    'THIRD-PARTY-NOTICES.txt': 'packaging/generated/THIRD-PARTY-NOTICES.txt',
  }
  if (guide) {
    const filename = `INSTALL-${guide}.txt`
    payload[filename] = join('packaging/guides', filename)
  }
  execFileSync('python3', [join(import.meta.dirname, 'write_zip.py'), join(output, name + '.zip')], {
    input: JSON.stringify({ payload, folder, version }),
  })
}

const portableName = `${product} Portable ${version}`
archive(`${product} Setup ${version} (Windows)`, setup, 'WINDOWS')
archive(portableName, portable, null, portableName + '/')
archive(`${product}-${version}.AppImage (Linux)`, { ...linux, ...deb }, 'LINUX')
archive(`${product} Setup ${version} (Windows)-Nexus`, setup, 'WINDOWS-NEXUS')
archive(`${portableName} (Windows)-Nexus`, portable)
archive(`${product} ${version} (Linux AppImage)-Nexus`, linux, 'LINUX-APPIMAGE-NEXUS')
archive(`${product} ${version} (Linux .deb)-Nexus`, deb, 'LINUX-DEB-NEXUS')
