import { execFileSync } from 'node:child_process'
import process from 'node:process'
import { copyFileSync, existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import dev from '../src-tauri/tauri.conf.json' with { type: 'json' }
import prod from '../src-tauri/tauri.prod.conf.json' with { type: 'json' }
import { writeGuide, writeUninstaller } from './guides.mjs'
import './icons.mjs'

execFileSync(process.execPath, ['packaging/notices.mjs'], { stdio: 'inherit' })
if (existsSync('.env')) process.loadEnvFile()

const production = process.argv.includes('--prod')
const channel = production ? 'prod' : 'dev'
const windows = process.platform === 'win32'
const config = production ? prod : dev
const { productName, version, mainBinaryName } = config

const notices = 'THIRD-PARTY-NOTICES.txt'
const rule = 'text-chat-overlay-keepabove.kwinrule'
if (windows) {
  config.bundle.resources = {
    [`../${writeGuide('windows-setup', channel)}`]: 'INSTALL.txt',
    [`../packaging/generated/${notices}`]: notices,
  }
} else {
  const share = `/usr/share/${mainBinaryName}`
  const uninstaller = writeUninstaller(channel)
  const files = kind => ({
    [`${share}/uninstall.sh`]: `../${uninstaller}`,
    [`${share}/${rule}`]: `../packaging/linux/${rule}`,
    [`/usr/share/doc/${mainBinaryName}/INSTALL.txt`]: `../${writeGuide(kind, channel)}`,
    [`/usr/share/doc/${mainBinaryName}/${notices}`]: `../packaging/generated/${notices}`,
  })
  config.bundle.linux = {
    appimage: { files: files('linux-appimage'), bundleMediaFramework: true },
    deb: { files: files('linux-deb'), recommends: ['kdotool', 'xdotool'] },
  }
}

const args = ['build', '--config', JSON.stringify(config)]
if (production) args.push('--features', 'prod')
const release = 'src-tauri/target/release'
rmSync('artifacts', { recursive: true, force: true })
mkdirSync('artifacts')

function stage(format, suffix, filename) {
  const dir = `${release}/bundle/${format}`
  const files = readdirSync(dir).filter(file => file.startsWith(`${productName}_${version}_`) && file.endsWith(suffix))
  if (files.length !== 1) throw new Error(`Expected one ${format} output`)
  copyFileSync(`${dir}/${files[0]}`, `artifacts/${productName}${filename}`)
}

function build(...options) {
  execFileSync(process.execPath, [
    'node_modules/@tauri-apps/cli/tauri.js', ...args, ...options, '--', '--locked',
  ], { stdio: 'inherit' })
}

/** apt skips a package with the installed version, and all Dev builds share theirs. */
function numberDeb(file) {
  const built = execFileSync('git', ['log', '-1', '--format=%cd', '--date=format-local:%Y%m%d%H%M%S'],
    { encoding: 'utf8', env: { ...process.env, TZ: 'UTC' } }).trim()
  const folder = mkdtempSync(`${tmpdir()}/tco-deb-`)
  execFileSync('dpkg-deb', ['-R', file, folder])
  const control = `${folder}/DEBIAN/control`
  writeFileSync(control, readFileSync(control, 'utf8').replace(/^Version: .*$/m, `Version: ${version}+${built}`))
  execFileSync('dpkg-deb', ['--root-owner-group', '-b', folder, file], { stdio: 'inherit' })
  rmSync(folder, { recursive: true })
}

build('--bundles', windows ? 'nsis' : 'appimage,deb')
if (windows) {
  stage('nsis', '.exe', ` Setup ${version}.exe`)
  build('--no-bundle', '--features', 'portable')
  copyFileSync(`${release}/${mainBinaryName}.exe`, `artifacts/${productName} Portable ${version}.exe`)
} else {
  stage('appimage', '.AppImage', `-${version}.AppImage`)
  stage('deb', '.deb', `-${version}.deb`)
  if (!production) numberDeb(`artifacts/${productName}-${version}.deb`)
}
