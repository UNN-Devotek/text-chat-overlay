export interface AccelKeyEvent {
  key: string
  ctrlKey?: boolean
  metaKey?: boolean
  altKey?: boolean
  shiftKey?: boolean
}

export const BLOCKED_KEYS = new Set([
  'Escape',
  'Control', 'Shift', 'Alt', 'Meta', 'AltGraph', 'Hyper', 'Super',
  'CapsLock', 'NumLock', 'ScrollLock',
  'Pause', 'ContextMenu',
  'Unidentified', 'Dead', 'Process', 'Compose',
  'BrightnessDown', 'BrightnessUp',
  'KeyboardBacklightDown', 'KeyboardBacklightToggle', 'KeyboardBacklightUp',
  'Power', 'Standby', 'WakeUp', 'Hibernate', 'SleepModeToggle',
])

export const GAME_RESERVED_KEYS: Record<string, string> = {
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

export function accelFromEvent(e: AccelKeyEvent): string | null {
  let key = e.key
  if (!key || BLOCKED_KEYS.has(key) || key.startsWith('Dead')) return null

  const mods: string[] = []
  if (e.ctrlKey || e.metaKey) mods.push('CommandOrControl')
  if (e.altKey) mods.push('Alt')
  if (e.shiftKey) mods.push('Shift')

  if (key === ' ') key = 'Space'
  else if (key === '+') key = 'Plus'
  else if (key.startsWith('Arrow')) key = key.slice(5)
  else if (key === 'Enter') key = 'Return'
  else if (key.length === 1) key = key.toUpperCase()

  return [...mods, key].join('+')
}

export function prettyAccel(accel: string): string {
  if (!accel) return 'Unbound'
  return accel
    .replace(/CommandOrControl/g, 'Ctrl')
    .replace(/\+/g, ' + ')
}

export function gameReservedWarning(accel: string): string | null {
  if (!accel) return null
  if (/^(CommandOrControl|Ctrl|Control|Cmd|Command|Shift|Alt|Option|Super|Meta|Hyper)\+/i.test(accel)) {
    return null
  }
  const action = GAME_RESERVED_KEYS[accel]
  if (!action) return null
  return `Fallout 76 uses ${accel} for ${action}. Capturing this key can prevent game input or trigger both the overlay and the game. Add a modifier such as Alt+${accel} instead.`
}
