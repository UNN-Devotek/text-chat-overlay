import { execFileSync } from 'node:child_process'
import process from 'node:process'
import { copyFileSync, existsSync, mkdirSync, readdirSync, rmSync } from 'node:fs'
import { resolve } from 'node:path'
import dev from '../src-tauri/tauri.conf.json' with { type: 'json' }
import prod from '../src-tauri/tauri.prod.conf.json' with { type: 'json' }
import { bridgeOf } from './release/files.mjs'
import './icons.mjs'

execFileSync(process.execPath, ['packaging/notices.mjs'], { stdio: 'inherit' })
if (existsSync('.env')) process.loadEnvFile()

const production = process.argv.includes('--prod')
const windows = process.platform === 'win32'
const stamp = process.env.TCO_STAMP ?? new Date().toISOString().replace(/\D/g, '').slice(0, 14)
const config = production ? prod : { ...dev, version: `${prod.version}-dev.${stamp}` }
const { productName, version, mainBinaryName } = config

const channel = production ? 'prod' : 'dev'
const bridge = bridgeOf(channel)
if (!existsSync(`bridge-mod/${bridge}`)) {
  throw new Error(`Missing bridge-mod/${bridge}. Build it with python3 package.py in bridge-mod`)
}
process.env.TCO_BRIDGE_ARCHIVE = resolve('packaging/generated/TextChatServerBridge.ba2')
execFileSync(windows ? 'python' : 'python3', ['-B', '-c',
  'import sys, package; package.extract(*sys.argv[1:])', bridge, channel, process.env.TCO_BRIDGE_ARCHIVE,
], { cwd: 'bridge-mod', stdio: 'inherit' })

const notices = 'THIRD-PARTY-NOTICES.txt'
const guide = 'INSTALL-LINUX.txt'
const rule = 'text-chat-overlay-keepabove.kwinrule'
if (windows) {
  config.bundle.resources = {
    '../packaging/guides/INSTALL-WINDOWS.txt': 'INSTALL-WINDOWS.txt',
    [`../packaging/generated/${notices}`]: notices,
  }
} else {
  const share = `/usr/share/${mainBinaryName}`
  const files = {
    [`${share}/${rule}`]: `../packaging/linux/${rule}`,
    [`/usr/share/doc/${mainBinaryName}/${guide}`]: `../packaging/guides/${guide}`,
    [`/usr/share/doc/${mainBinaryName}/${notices}`]: `../packaging/generated/${notices}`,
  }
  config.bundle.linux = {
    appimage: { files, bundleMediaFramework: true },
    deb: { files, recommends: ['kdotool', 'xdotool'] },
  }
}

const args = ['build', '--config', JSON.stringify(config)]
if (production) args.push('--features', 'prod')
const release = 'src-tauri/target/release'
rmSync('artifacts', { recursive: true, force: true })
mkdirSync('artifacts')

function stage(format, suffix, filename) {
  const dir = `${release}/bundle/${format}`
  const files = readdirSync(dir).filter(file => file.includes(`_${version}_`) && file.endsWith(suffix))
  if (files.length !== 1) throw new Error(`Expected one ${format} output`)
  copyFileSync(`${dir}/${files[0]}`, `artifacts/${productName}${filename}`)
}

function build(...options) {
  execFileSync(process.execPath, [
    'node_modules/@tauri-apps/cli/tauri.js', ...args, ...options, '--', '--locked',
  ], { stdio: 'inherit' })
}

build('--bundles', windows ? 'nsis' : 'appimage,deb')
if (windows) {
  stage('nsis', '.exe', ` Setup ${version}.exe`)
  build('--no-bundle', '--features', 'portable')
  copyFileSync(`${release}/${mainBinaryName}.exe`, `artifacts/${productName} Portable ${version}.exe`)
} else {
  stage('appimage', '.AppImage', `-${version}.AppImage`)
  stage('deb', '.deb', `-${version}.deb`)
}
