import { execFileSync } from 'node:child_process'
import process from 'node:process'
import { copyFileSync, existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import dev from '../src-tauri/tauri.conf.json' with { type: 'json' }
import prod from '../src-tauri/tauri.prod.conf.json' with { type: 'json' }
import { writeGuide } from './guides.mjs'
import './icons.mjs'

execFileSync(process.execPath, ['packaging/notices.mjs'], { stdio: 'inherit' })
if (existsSync('.env')) process.loadEnvFile()

const production = process.argv.includes('--prod')
const channel = production ? 'prod' : 'dev'
const windows = process.platform === 'win32'
const config = production ? prod : dev
const { productName, version, mainBinaryName } = config

const notices = 'THIRD-PARTY-NOTICES.txt'
const license = 'LICENSE.txt'
const rule = 'text-chat-overlay-keepabove.kwinrule'
if (windows) {
  config.bundle.resources = {
    ...(!production && { '../packaging/guides/DEV-BUILD.txt': 'DEV-BUILD.txt' }),
    [`../${writeGuide('windows-setup', channel)}`]: 'INSTALL.txt',
    [`../packaging/generated/${notices}`]: notices,
    '../LICENSE': license,
  }
} else {
  const share = `/usr/share/${mainBinaryName}`
  const files = kind => ({
    [`${share}/${rule}`]: `../packaging/linux/${rule}`,
    [`/usr/share/doc/${mainBinaryName}/INSTALL.txt`]: `../${writeGuide(kind, channel)}`,
    [`/usr/share/doc/${mainBinaryName}/${notices}`]: `../packaging/generated/${notices}`,
    [`/usr/share/doc/${mainBinaryName}/${license}`]: '../LICENSE',
  })
  config.bundle.linux = {
    appimage: { files: { ...files('linux-appimage'), ...libraryLicenses() }, bundleMediaFramework: true },
    deb: { files: files('linux-deb'), recommends: ['kdotool', 'xdotool'] },
  }
}

/**
 * linuxdeploy copies the copyright file of the linked libraries, but not of plugins and of those that Ubuntu
 * registers under `/lib`. The files name the GNU licenses by their path on Ubuntu.
 */
function libraryLicenses() {
  const packages = ['dconf-gsettings-backend', 'glib-networking', 'gstreamer1.0-gl', 'gstreamer1.0-plugins-base',
    'gstreamer1.0-plugins-good', 'gstreamer1.0-x', 'libayatana-appindicator3-1', 'libbz2-1.0', 'libcap2', 'libdbus-1-3',
    'libkeyutils1', 'liblzma5', 'libncurses6', 'libncursesw6', 'libpcre3', 'librsvg2-common', 'libselinux1', 'libtinfo6']
  const texts = ['Apache-2.0', 'GFDL-1.2', 'GFDL-1.3', 'GPL-2', 'GPL-3', 'LGPL-2', 'LGPL-2.1', 'LGPL-3', 'MPL-1.1', 'MPL-2.0']
  const paths = [...packages.map(name => `/usr/share/doc/${name}/copyright`),
    ...texts.map(name => `/usr/share/common-licenses/${name}`)]
  return Object.fromEntries(paths.filter(path => existsSync(path)).map(path => [path, path]))
}

/** The overlay carries these files itself, because the portable EXE has nothing beside it. */
function embedDocuments(guides) {
  const folder = 'packaging/generated/documents'
  rmSync(folder, { recursive: true, force: true })
  mkdirSync(folder)
  for (const [name, kind] of Object.entries(guides)) copyFileSync(writeGuide(kind, channel), `${folder}/${name}`)
  copyFileSync(`packaging/generated/${notices}`, `${folder}/${notices}`)
  if (!windows) copyFileSync(`packaging/linux/${rule}`, `${folder}/${rule}`)
  if (!production) copyFileSync('packaging/guides/DEV-BUILD.txt', `${folder}/DEV-BUILD.txt`)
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

embedDocuments(windows ? { 'INSTALL.txt': 'windows-setup' }
  : { 'INSTALL-AppImage.txt': 'linux-appimage', 'INSTALL-Debian.txt': 'linux-deb' })
build('--bundles', windows ? 'nsis' : 'appimage,deb')
if (windows) {
  stage('nsis', '.exe', ` Setup ${version}.exe`)
  embedDocuments({ 'INSTALL.txt': 'windows-portable' })
  build('--no-bundle', '--features', 'portable')
  copyFileSync(`${release}/${mainBinaryName}.exe`, `artifacts/${productName} Portable ${version}.exe`)
} else {
  stage('appimage', '.AppImage', `-${version}.AppImage`)
  stage('deb', '.deb', `-${version}.deb`)
  if (!production) numberDeb(`artifacts/${productName}-${version}.deb`)
}
