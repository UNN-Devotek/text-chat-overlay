// Packs the published files for Nexus Mods, which takes only archives.
import { execFileSync } from 'node:child_process'
import { existsSync, mkdirSync } from 'node:fs'
import { join } from 'node:path'
import { writeGuide } from '../guides.mjs'
import { asset, packages, products } from '../release/files.mjs'

const root = join(import.meta.dirname, '../..')
const rule = 'text-chat-overlay-keepabove.kwinrule'
const portable = `${products.prod} Portable/`
const extras = {
  'windows-portable': {
    [`${portable}TCOData/prod/KEEP-TCOData-WITH-THE-EXE.txt`]: join(root, 'packaging/guides/KEEP-TCOData-WITH-THE-EXE.txt'),
  },
  'linux-appimage': { [rule]: join(root, 'packaging/linux', rule) },
}

mkdirSync('archives', { recursive: true })
for (const kind of Object.keys(packages('all'))) {
  const name = asset(kind)
  const path = join('verified', name)
  if (!existsSync(path)) continue
  const payload = {
    [(kind === 'windows-portable' ? portable : '') + name]: path,
    'INSTALL.txt': writeGuide(kind, 'prod'),
    'LICENSE.txt': join(root, 'LICENSE'),
    'THIRD-PARTY-NOTICES.txt': 'packaging/generated/THIRD-PARTY-NOTICES.txt',
    ...extras[kind],
  }
  execFileSync('python3', [join(import.meta.dirname, 'write_zip.py'), join('archives', kind + '.zip')], {
    input: JSON.stringify(payload),
  })
}
