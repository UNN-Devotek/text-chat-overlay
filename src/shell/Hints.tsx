import { useProjection } from '../ipc/store'
import type { Action, Key } from '../ipc/types'

const SHORT: [RegExp, string][] = [
  [/CommandOrControl/, 'Ctrl'], [/Numpad/, 'Num '], [/PageUp/, 'PgUp'], [/PageDown/, 'PgDn'], [/Insert/, 'Ins'], [/Delete/, 'Del'],
]
const shortKey = (keybind: string) =>
  SHORT.reduce((text, [pattern, short]) => text.replace(pattern, short), keybind)

function hintText(keys: Key[]): string {
  const bound = (action: Action) => shortKey(keys.find(key => key.action === action)?.keybind ?? '')
  const [focus, toggle, prev, next, settings] =
    (['focus', 'toggle', 'prevChannel', 'nextChannel', 'settings'] as const).map(bound)
  const cycle = prev && next ? `${prev}/${next} cycle` : prev ? `${prev} prev ch` : next && `${next} next ch`
  return [focus && `${focus} chat`, toggle && `${toggle} hide`, cycle, settings && `${settings} settings`, '/help']
    .filter(Boolean).join(' · ')
}

export function Hints() {
  const visible = useProjection(({ state }) => state.preferences.appearance.showHints)
  const keys = useProjection(({ state }) => state.preferences.keys)
  const { version, channel } = useProjection(({ state }) => state.build)
  if (!visible) return null
  return (
    <footer className="hints">
      <span className="hints-keys">{hintText(keys)}</span>
      <span>v{version}{channel === 'dev' && ' [DEV]'}</span>
    </footer>
  )
}
