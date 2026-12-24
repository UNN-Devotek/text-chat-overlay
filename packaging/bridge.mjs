import { execFileSync } from 'node:child_process'
import { mkdirSync, readFileSync } from 'node:fs'
import { join, resolve } from 'node:path'
import process from 'node:process'

const source = join(import.meta.dirname, '../bridge-mod')
const [, version] = readFileSync(join(source, 'package.py'), 'utf8').match(/^VERSION = "([\d.]+)"$/m)
export const bridge = `TextChatServerBridge-${version}.zip`

/** Validates the ZIP in `folder`, extracts its BA2 and returns the absolute path. */
export function extractBridge(folder) {
  const output = resolve('packaging/generated/TextChatServerBridge.ba2')
  mkdirSync('packaging/generated', { recursive: true })
  execFileSync(process.platform === 'win32' ? 'python' : 'python3', ['-B', '-c',
    'import sys, package; package.extract(*sys.argv[1:])', resolve(folder, bridge), output,
  ], { cwd: source, stdio: 'inherit' })
  return output
}
