interface AccelKeyEvent {
  key: string
  code?: string
  ctrlKey?: boolean
  metaKey?: boolean
  altKey?: boolean
  shiftKey?: boolean
}

/** Rust can register only these keys. */
const BINDABLE_KEY = new RegExp('^([!-~]|F([1-9]|1[0-9]|2[0-4])|Space|Return|Tab|Backspace|Insert|Delete|Home|End'
  + '|PageUp|PageDown|Left|Right|Up|Down|PrintScreen'
  + '|Numpad([0-9]|Add|Subtract|Multiply|Divide|Decimal|Enter))$')

const GAME_RESERVED_KEYS: Record<string, string> = {
  Tab: 'Pip-Boy',
  Space: 'jump',
  E: 'interact',
  R: 'reload',
  Q: 'quick action',
  F: 'melee / take all',
  C: 'crouch',
  V: 'bash',
  T: 'voice',
  W: 'move forward',
  A: 'move left',
  S: 'move back',
  D: 'move right',
}

/** WebKitGTK does not identify Tab while Shift is down. */
export const keyOf = ({ key, code }: AccelKeyEvent) => key === 'Unidentified' && code === 'Tab' ? code : key

/** Windows reports the numpad without Num Lock as the ordinary Insert, Home and so on. */
const isNumpad = ({ key, code }: AccelKeyEvent, windows: boolean) =>
  code?.startsWith('Numpad') && (!windows || key.length === 1 || key === 'Enter')

export function accelFromEvent(e: AccelKeyEvent, windows = false): string | null {
  let key = isNumpad(e, windows) ? e.code! : keyOf(e)
  const mods: string[] = []
  if (e.ctrlKey || e.metaKey) mods.push('CommandOrControl')
  if (e.altKey) mods.push('Alt')
  if (e.shiftKey) mods.push('Shift')

  if (key === ' ') key = 'Space'
  else if (key.startsWith('Arrow')) key = key.slice(5)
  else if (key === 'Enter') key = 'Return'
  else if (key.length === 1) key = key.toUpperCase()
  if (!BINDABLE_KEY.test(key)) return null

  return [...mods, key].join('+')
}

export function prettyAccel(accel: string): string {
  if (!accel) return 'Unbound'
  return accel
    .replace(/CommandOrControl/g, 'Ctrl')
    .replace(/Numpad/, 'Num ')
    .replace(/\+(?!$)/g, ' + ')
}

export function gameReservedWarning(accel: string): string | null {
  const action = GAME_RESERVED_KEYS[accel]
  if (!action) return null
  return `Fallout 76 uses ${accel} for ${action}. Capturing this key can prevent game input or trigger both the overlay and the game. Add a modifier such as Alt+${accel} instead.`
}
