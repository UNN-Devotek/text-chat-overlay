import { usePalette } from '../chat/contrast'
import { Letters } from '../chat/Letters'
import { useProjection } from '../ipc/store'
import type { Action, Key, State } from '../ipc/types'

const SHORT: [RegExp, string][] = [
  [/CommandOrControl/, 'Ctrl'], [/Numpad/, 'Num '], [/PageUp/, 'PgUp'], [/PageDown/, 'PgDn'], [/Insert/, 'Ins'], [/Delete/, 'Del'],
]
/** Another program or action holds the key, or the system refuses it. */
const REFUSED: Key['status'][] = ['conflicting', 'unavailable']
/** Empty without a key that works. */
export const shortKey = (keys: Key[], action: Action) =>
  SHORT.reduce((text, [pattern, short]) => text.replace(pattern, short),
    keys.find(({ action: bound, status }) => bound === action && !REFUSED.includes(status))?.keybind ?? '')

/**
 * The key that ends click-through. Outside the game the overlay then holds no key, except without a tray, where the chat
 * key still brings it back.
 */
export function releaseKey({ window: { running, tray }, preferences: { keys } }: State): string {
  return running && shortKey(keys, 'clickThrough') || (running || !tray) && shortKey(keys, 'focus') || ''
}

function hintText(keys: Key[]): string {
  const bound = (action: Action) => shortKey(keys, action)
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
  const palette = usePalette()
  if (!visible) return null
  const text = hintText(keys)
  const build = `v${version}${channel === 'dev' ? ' [DEV]' : ''}`
  const paint = (part: string, from: number, to: number) => palette.helpText.length > 1
    ? <Letters text={part} stops={palette.helpText} palette={palette} from={from} to={to} /> : part
  return (
    <footer className="hints">
      <span className="hints-keys">{paint(text, 0, 0.85)}</span>
      <span>{paint(build, 0.85, 1)}</span>
    </footer>
  )
}
