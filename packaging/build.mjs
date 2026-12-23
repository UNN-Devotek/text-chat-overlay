import { execFileSync } from 'node:child_process'
import process from 'node:process'
import { copyFileSync, existsSync, mkdirSync, readdirSync, rmSync } from 'node:fs'
import dev from '../src-tauri/tauri.conf.json' with { type: 'json' }
import prod from '../src-tauri/tauri.prod.conf.json' with { type: 'json' }
import './icons.mjs'

if (existsSync('.env')) process.loadEnvFile()

const production = process.argv.includes('--prod')
const windows = process.platform === 'win32'
const stamp = process.env.TCO_STAMP ?? new Date().toISOString().replace(/\D/g, '').slice(0, 14)
const config = production ? prod : { ...dev, version: `${prod.version}-dev.${stamp}` }
const { productName, version, mainBinaryName } = config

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
