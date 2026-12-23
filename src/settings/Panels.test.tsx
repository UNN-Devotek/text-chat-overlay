// @vitest-environment jsdom
import { act } from 'react'
import { createRoot } from 'react-dom/client'
import { afterEach, describe, expect, test } from 'vitest'
import type { Backend } from '../ipc/backend'
import { state as sample } from '../ipc/fixtures'
import { StoreContext, createStore } from '../ipc/store'
import type { Command, Commands, Fault, State } from '../ipc/types'
import { Panels } from './Panels'

type CallRecord = { command: Command, input: unknown }

const cleanups: (() => void)[] = []

afterEach(() => {
  while (cleanups.length) cleanups.pop()?.()
})

function renderPanels(
  mutate: (s: State) => void,
  onCall?: <K extends Command>(command: K, input: Commands[K][0]) => Commands[K][1] | Promise<Commands[K][1]>,
) {
  const initial: State = structuredClone(sample)
  mutate(initial)
  const calls: CallRecord[] = []

  const backend: Backend = {
    async call<K extends Command>(command: K, input: Commands[K][0]) {
      calls.push({ command, input })
      if (onCall) return await onCall(command, input)
      return null as Commands[K][1]
    },
    async subscribe(listener) {
      listener({ accountGeneration: '1', kind: 'snapshot', state: initial, rows: [], drafts: [] })
    },
  }
  const store = createStore(backend)
  void store.start()

  const host = document.createElement('div')
  document.body.append(host)
  const root = createRoot(host)
  act(() => {
    root.render(
      <StoreContext.Provider value={store}>
        <Panels />
      </StoreContext.Provider>,
    )
  })

  cleanups.push(() => {
    act(() => root.unmount())
    host.remove()
  })

  return { host, calls }
}

function clickButton(container: HTMLElement, text: string | RegExp) {
  const buttons = [...container.querySelectorAll('button')]
  const btn = buttons.find(b =>
    typeof text === 'string' ? b.textContent?.trim() === text : text.test(b.textContent ?? ''),
  )
  if (!btn) throw new Error(`Button not found: ${text}`)
  act(() => {
    btn.click()
  })
  return btn
}

describe('Panels', () => {
  test('renders nothing when panel is none', () => {
    const { host } = renderPanels(s => {
      s.window.panel = 'none'
    })
    expect(host.innerHTML).toBe('')
  })

  test('shortcut capture handles commit, clear, game-reserved warning and conflict fault', async () => {
    let failConflict = false
    const { host, calls } = renderPanels(
      s => {
        s.window.panel = 'settings'
      },
      (command, input) => {
        if (command === 'binding' && (input as Commands['binding'][0]).kind === 'commit' && failConflict) {
          throw { code: 'conflict', owner: 'toggle' } satisfies Fault
        }
        return null as never
      },
    )

    clickButton(host, 'Keybinds')

    // Start capture on focus shortcut
    const focusBtn = host.querySelector('button[aria-label^="Open chat input shortcut"]') as HTMLButtonElement
    expect(focusBtn).not.toBeNull()
    await act(async () => {
      focusBtn.click()
    })
    expect(calls.some(c => c.command === 'binding' && (c.input as { kind: string }).kind === 'begin')).toBe(true)

    // Press bare Tab -> shows game-reserved warning without committing yet
    await act(async () => {
      window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Tab', bubbles: true, cancelable: true }))
    })
    expect(host.textContent).toContain('Pip-Boy')
    expect(calls.some(c => c.command === 'binding' && (c.input as { kind: string }).kind === 'commit')).toBe(false)

    // Accept warning -> commits with accepted: true
    await act(async () => {
      clickButton(host, 'Bind anyway')
    })
    const commitCall = calls.find(c => c.command === 'binding' && (c.input as { kind: string }).kind === 'commit')
    expect(commitCall?.input).toEqual({
      kind: 'commit',
      binding: { action: 'focus', keybind: 'Tab', accepted: true },
    })

    // Conflict path -> shows owner label
    failConflict = true
    await act(async () => {
      focusBtn.click()
    })
    await act(async () => {
      window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Delete', bubbles: true, cancelable: true }))
    })
    expect(host.textContent).toContain('Already assigned to Show / hide overlay.')

    // Escape clears binding
    failConflict = false
    await act(async () => {
      focusBtn.click()
    })
    await act(async () => {
      window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true, cancelable: true }))
    })
    const lastCommit = [...calls]
      .reverse()
      .find(c => c.command === 'binding' && (c.input as { kind: string }).kind === 'commit')
    expect(lastCommit?.input).toEqual({
      kind: 'commit',
      binding: { action: 'focus', keybind: '', accepted: false },
    })
  })

  test('appearance and notification sliders enforce documented ranges and steps', () => {
    const { host } = renderPanels(s => {
      s.window.panel = 'settings'
    })

    clickButton(host, 'Keybinds')
    const volRange = host.querySelector('input[type="range"]') as HTMLInputElement
    expect(volRange.min).toBe('0')
    expect(volRange.max).toBe('1')
    expect(volRange.step).toBe('0.01')

    clickButton(host, 'Appearance')
    const ranges = [...host.querySelectorAll('input[type="range"]')] as HTMLInputElement[]
    const specs = ranges.map(r => [r.min, r.max, r.step])
    expect(specs).toEqual([
      ['0', '1', '0.01'],     // Background Opacity
      ['0.3', '1', '0.01'],   // Text Opacity
      ['0', '1', '0.01'],     // Scanline Intensity
      ['9', '22', '1'],       // Scale (font size)
      ['5', '120', '1'],      // Auto-hide delay
    ])
  })

  test('account panel renders every sign-in state and recovery control', async () => {
    // signingIn offers Cancel and hides Sign in
    const r1 = renderPanels(s => {
      s.window.panel = 'account'
      s.account.status = 'signingIn'
      s.account.canSignIn = true
    })
    expect(r1.host.textContent).toContain('Finish signing in in your browser.')
    expect([...r1.host.querySelectorAll('button')].some(b => b.textContent?.trim() === 'Cancel')).toBe(true)
    expect([...r1.host.querySelectorAll('button')].some(b => b.textContent?.trim() === 'Sign in')).toBe(false)

    // unreadable offers Retry and Choose game folder
    const r2 = renderPanels(s => {
      s.window.panel = 'account'
      s.account.status = 'unreadable'
      s.account.canSignIn = false
    })
    expect(r2.host.textContent).toContain('Can’t read the Text Chat file.')
    expect([...r2.host.querySelectorAll('button')].some(b => b.textContent?.trim() === 'Sign in')).toBe(false)
    expect([...r2.host.querySelectorAll('button')].some(b => b.textContent?.trim() === 'Retry')).toBe(true)

    // expired, invalid, signedOut and refreshUnsaved
    const r3 = renderPanels(s => {
      s.window.panel = 'account'
      s.account.status = 'expired'
      s.account.refreshUnsaved = true
      s.account.choices = [
        { account: { source: 'mod', id: '100' }, expiryMs: null, available: true },
        { account: { source: 'mod', id: '20' }, expiryMs: null, available: false },
      ]
    })
    expect(r3.host.textContent).toContain('Sign-in expired. Sign in again.')
    expect(r3.host.textContent).toContain('Sign-in renewed for this session only.')
    // Numeric ordering: ID 20 appears before ID 100, and unavailable choice is disabled
    const text = r3.host.textContent ?? ''
    expect(text.indexOf('ID 20')).toBeLessThan(text.indexOf('ID 100'))
    const switchButtons = [...r3.host.querySelectorAll('button')].filter(b => b.textContent?.trim() === 'Switch account')
    expect(switchButtons[0]?.disabled).toBe(true)
    expect(switchButtons[1]?.disabled).toBe(false)

    const r4 = renderPanels(s => {
      s.window.panel = 'account'
      s.account.status = 'invalid'
    })
    expect(r4.host.textContent).toContain('Sign-in rejected. Sign in again.')

    const r5 = renderPanels(s => {
      s.window.panel = 'account'
      s.account.status = 'signedOut'
      s.account.selected = null
    })
    expect(r5.host.textContent).toContain('Signed out of the overlay. Sign in to reconnect.')
  })

  test('setup wizard gates step 1 on usable account and submits bindings on finish', async () => {
    const blocked = renderPanels(s => {
      s.window.panel = 'setup'
      s.account.status = 'none'
      s.account.selected = null
    })
    const nextDisabled = [...blocked.host.querySelectorAll('button')].find(b => b.textContent?.trim() === 'Next')
    expect(nextDisabled?.disabled).toBe(true)

    const ready = renderPanels(s => {
      s.window.panel = 'setup'
      s.account.status = 'ready'
      s.account.selected = { source: 'service', id: '42' }
    })
    clickButton(ready.host, 'Next')
    expect(ready.host.textContent).toContain('Only Local, Party and Server sends need the optional server bridge mod.')
    clickButton(ready.host, 'Skip')
    expect(ready.host.textContent).toContain('Choose separate overlay shortcuts')
    await act(async () => {
      clickButton(ready.host, 'Finish')
    })
    const finishCall = ready.calls.find(c => c.command === 'panel' && (c.input as { kind: string }).kind === 'finish')
    expect(finishCall).toBeDefined()
  })
})
