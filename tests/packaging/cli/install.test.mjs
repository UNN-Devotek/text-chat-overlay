import assert from 'node:assert/strict'
import { execFile, spawn } from 'node:child_process'
import { once } from 'node:events'
import { createHash } from 'node:crypto'
import { copyFileSync, existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { createServer } from 'node:http'
import { tmpdir } from 'node:os'
import process from 'node:process'
import { test } from 'node:test'
import { setTimeout } from 'node:timers/promises'
import { promisify } from 'node:util'

const scripts = import.meta.dirname + '/../../../packaging/cli/'

test('managed AppImage plan, verification, upgrade and removal', async t => {
  const home = mkdtempSync(tmpdir() + '/tco cli-')
  t.after(() => rmSync(home, { recursive: true, force: true }))
  let downloads = 0
  let version = '1.0.0'
  let corrupt = false
  const server = createServer((req, res) => {
    downloads++
    const payload = `#!/bin/sh
set -eu
case "\${1-}" in ''|--appimage-extract-and-run) echo ${version} > "$HOME/reopened"; exit ;; esac
[ "$1" = --appimage-extract ]
dir=squashfs-root/usr/share
mkdir -p "$dir/doc/text-chat-overlay" "$dir/text-chat-overlay" "$dir/icons/hicolor/256x256/apps"
echo ${version} > "$dir/doc/text-chat-overlay/INSTALL.txt"
touch "$dir/text-chat-overlay/text-chat-overlay-keepabove.kwinrule" "$dir/text-chat-overlay/uninstall.sh" "$dir/icons/hicolor/256x256/apps/text-chat-overlay.png"
`
    const sha256 = createHash('sha256').update(payload).digest('hex')
    const asset = { kind: 'linux-appimage', name: 'app', url: base + '/download/app', size: payload.length, sha256 }
    if (req.url === '/latest/download/index.json') {
      res.end(`{"version":"${version}","files":[\n${JSON.stringify(asset)},\n{}\n]}`)
    } else {
      res.end(corrupt ? payload.replace(version, '0.0.0') : payload)
    }
  })
  await new Promise(resolve => server.listen(0, '127.0.0.1', resolve))
  t.after(() => server.close())
  const base = 'http://127.0.0.1:' + server.address().port
  const script = readFileSync(scripts + 'install.sh', 'utf8')
  writeFileSync(home + '/install.sh', script.replace('https://github.com/UNN-Devotek/text-chat-overlay/releases', base)
    .replace('=https', '=http'))
  const run = (...args) => promisify(execFile)('sh', args, {
    cwd: home, env: { HOME: home, PATH: home + '/bin:' + process.env.PATH, XDG_CONFIG_HOME: home + '/.config' }, timeout: 10000,
  })
  const install = (...args) => run('install.sh', '--format', 'appimage', ...args)
  const uninstall = (...args) => run(scripts + 'uninstall.sh', ...args)
  const dir = home + '/.local/share/TextChatOverlay'
  const image = dir + '/Text Chat Overlay.AppImage'
  const marker = dir + '/.tco-version'
  const settings = home + '/.config/text-chat-overlay/settings.json'
  mkdirSync(home + '/.config/text-chat-overlay', { recursive: true })
  writeFileSync(settings, '{}')
  assert.match((await install('--print-plan')).stdout, /format=appimage/)
  assert.equal(downloads, 0)
  await install()
  const old = readFileSync(image, 'utf8')
  await install()
  assert.equal(downloads, 3)
  version = '1.1.0'
  corrupt = true
  await assert.rejects(install(), /SHA-256 mismatch/)
  assert.equal(readFileSync(image, 'utf8'), old)
  assert.equal(readFileSync(marker, 'utf8').trim(), '1.0.0')
  corrupt = false
  mkdirSync(home + '/mount/usr/bin', { recursive: true })
  const binary = home + '/mount/usr/bin/text-chat-overlay'
  copyFileSync('/bin/sleep', binary)
  const overlay = spawn(binary, ['60'], { env: { APPIMAGE: image } })
  t.after(() => overlay.kill('SIGKILL'))
  await once(overlay, 'spawn')
  await assert.rejects(uninstall('--purge'), /Quit Text Chat Overlay/)
  assert.ok(existsSync(settings) && overlay.exitCode === null)
  assert.ok(!existsSync(home + '/reopened'))
  const stopped = once(overlay, 'exit')
  await install()
  assert.equal((await stopped)[1], 'SIGTERM')
  for (let i = 0; i < 50 && !existsSync(home + '/reopened'); i++) await setTimeout(100)
  assert.equal(readFileSync(home + '/reopened', 'utf8').trim(), version)
  assert.ok(readFileSync(image, 'utf8').includes(version))
  assert.equal(readFileSync(marker, 'utf8').trim(), version)
  version = '1.0.0'
  const before = downloads
  assert.match((await install()).stdout, /Installed: 1\.1\.0\. Latest release: 1\.0\.0\./)
  assert.equal(downloads, before + 1)
  version = '1.1.0'
  const rules = home + '/.config/kwinrulesrc'
  mkdirSync(home + '/bin')
  writeFileSync(home + '/bin/kreadconfig6', '#!/bin/sh\necho user,text-chat-overlay-keepabove\n', { mode: 0o755 })
  writeFileSync(home + '/bin/kwriteconfig6', '#!/bin/sh\necho "$6=$7" >> "$HOME/changes"\n', { mode: 0o755 })
  writeFileSync(rules, '[text-chat-overlay-keepabove]\nabove=true\n[user]\nabove=false\n')
  const downloaded = home + '/Text Chat Overlay-1.0.0.AppImage'
  const foreign = home + '/Text Chat Overlay Dev-1.0.0.AppImage'
  const login = home + '/.config/autostart/Text Chat Overlay.desktop'
  mkdirSync(home + '/.config/autostart')
  for (const file of [downloaded, foreign, login]) writeFileSync(file, '')
  copyFileSync(scripts + 'uninstall.sh', home + '/uninstall.sh')
  await run('uninstall.sh')
  assert.ok(!existsSync(downloaded) && !existsSync(login) && existsSync(foreign))
  assert.equal(readFileSync(rules, 'utf8'), '[user]\nabove=false\n')
  assert.equal(readFileSync(home + '/changes', 'utf8'), 'rules=user\ncount=1\n')
  assert.ok(!existsSync(image) && !existsSync(marker) && existsSync(settings))
  await uninstall('--purge')
  assert.ok(!existsSync(settings))
})
