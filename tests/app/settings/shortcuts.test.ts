import { describe, expect, test } from 'vitest'
import { accelFromEvent, gameReservedWarning, prettyAccel } from '../../../src/settings/shortcuts'

describe('shortcuts', () => {
  test('normalizes modifiers, letters, arrows, Space, Return and a literal plus', () => {
    expect(accelFromEvent({ key: 'k', ctrlKey: true, shiftKey: true })).toBe('CommandOrControl+Shift+K')
    expect(accelFromEvent({ key: 'a', metaKey: true, altKey: true })).toBe('CommandOrControl+Alt+A')
    expect(accelFromEvent({ key: ' ' })).toBe('Space')
    expect(accelFromEvent({ key: '+', ctrlKey: true })).toBe('CommandOrControl++')
    expect(accelFromEvent({ key: 'ArrowLeft' })).toBe('Left')
    expect(accelFromEvent({ key: 'Enter', altKey: true })).toBe('Alt+Return')
    expect(accelFromEvent({ key: 'Insert' })).toBe('Insert')
    expect(accelFromEvent({ key: 'Unidentified', code: 'Tab', shiftKey: true })).toBe('Shift+Tab')
  })

  test('keeps the numpad apart from the main keys', () => {
    expect(accelFromEvent({ key: '5', code: 'Numpad5' })).toBe('Numpad5')
    expect(accelFromEvent({ key: 'Enter', code: 'NumpadEnter', altKey: true })).toBe('Alt+NumpadEnter')
    expect(accelFromEvent({ key: '5', code: 'Digit5' })).toBe('5')
    expect(accelFromEvent({ key: 'Insert', code: 'Numpad0' })).toBe('Numpad0')
    expect(accelFromEvent({ key: 'Insert', code: 'Numpad0' }, true)).toBe('Insert')
    expect(prettyAccel('Alt+NumpadAdd')).toBe('Alt + Num Add')
  })

  test('ignores keys that cannot be registered', () => {
    for (const key of ['Escape', 'Control', 'Shift', 'Alt', 'Meta', 'CapsLock', 'Pause', 'Unidentified', 'Dead', 'DeadAcute', 'Power',
      'AudioVolumeUp', 'F25', 'é', 'ß', 'ж']) {
      expect(accelFromEvent({ key })).toBeNull()
    }
  })

  test('formats CommandOrControl as Ctrl on all targets', () => {
    expect(prettyAccel('CommandOrControl+Shift+F1')).toBe('Ctrl + Shift + F1')
    expect(prettyAccel('CommandOrControl++')).toBe('Ctrl + +')
    expect(prettyAccel('+')).toBe('+')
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
