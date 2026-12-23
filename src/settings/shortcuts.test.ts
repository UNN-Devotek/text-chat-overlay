import { describe, expect, test } from 'vitest'
import { accelFromEvent, gameReservedWarning, prettyAccel } from './shortcuts'

describe('shortcuts', () => {
  test('normalizes modifiers, letters, arrows, Space, Return and literal Plus', () => {
    expect(accelFromEvent({ key: 'k', ctrlKey: true, shiftKey: true })).toBe('CommandOrControl+Shift+K')
    expect(accelFromEvent({ key: 'a', metaKey: true, altKey: true })).toBe('CommandOrControl+Alt+A')
    expect(accelFromEvent({ key: ' ' })).toBe('Space')
    expect(accelFromEvent({ key: '+' , ctrlKey: true })).toBe('CommandOrControl+Plus')
    expect(accelFromEvent({ key: 'ArrowLeft' })).toBe('Left')
    expect(accelFromEvent({ key: 'Enter', altKey: true })).toBe('Alt+Return')
    expect(accelFromEvent({ key: 'Insert' })).toBe('Insert')
  })

  test('ignores modifier-only, blocked and dead keys', () => {
    for (const key of ['Escape', 'Control', 'Shift', 'Alt', 'Meta', 'CapsLock', 'Pause', 'Unidentified', 'Dead', 'DeadAcute', 'Power']) {
      expect(accelFromEvent({ key })).toBeNull()
    }
  })

  test('formats CommandOrControl as Ctrl on all targets', () => {
    expect(prettyAccel('CommandOrControl+Shift+F1')).toBe('Ctrl + Shift + F1')
    expect(prettyAccel('')).toBe('Unbound')
  })

  test('warns on bare Fallout 76 gameplay keys and allows modified combos', () => {
    expect(gameReservedWarning('Tab')).toContain('Pip-Boy')
    expect(gameReservedWarning('Space')).toContain('jump')
    expect(gameReservedWarning('W')).toContain('move forward')
    expect(gameReservedWarning('Alt+Tab')).toBeNull()
    expect(gameReservedWarning('CommandOrControl+W')).toBeNull()
    expect(gameReservedWarning('Insert')).toBeNull()
  })
})
