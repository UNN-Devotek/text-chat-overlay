// @vitest-environment jsdom
import { act } from 'react'
import { fireEvent, within } from '@testing-library/react'
import { createRoot } from 'react-dom/client'
import { afterEach, describe, expect, test, vi, onTestFinished } from 'vitest'
import type { Backend } from '../../../src/ipc/backend'
import { state as sample } from '../ipc/fixtures'
import { StoreContext, createStore } from '../../../src/ipc/store'
import type { BridgeMode, Command, Commands, Fault, State, Update } from '../../../src/ipc/types'
import { ShellContext, createSurface } from '../../../src/shell/surface'
import { Panels } from '../../../src/settings/Panels'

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
  let send: (update: Update) => void

  const backend: Backend = {
    async call<K extends Command>(command: K, input: Commands[K][0]) {
      calls.push({ command, input })
      if (onCall) return await onCall(command, input)
      return null as Commands[K][1]
    },
    async subscribe(listener) {
      send = listener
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
        <ShellContext value={{ surface: createSurface(store), notify: () => {}, report: () => {} }}>
          <Panels />
        </ShellContext>
      </StoreContext.Provider>,
    )
  })

  cleanups.push(() => {
    act(() => root.unmount())
    host.remove()
  })

  const publish = (change: (preferences: State['preferences']) => void) => act(async () => {
    const value = structuredClone(store.get()!.state.preferences)
    change(value)
    send({ accountGeneration: '1', kind: 'state', change: { kind: 'preferences', value } })
  })
  return { host, calls, publish }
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

const swatch = (host: HTMLElement, label: string) => host.querySelector<HTMLElement>(`[aria-label^="${label}: "]`)!

function enterColor(host: HTMLElement, label: string, value: string) {
  if (!host.querySelector('.tco-picker')) fireEvent.click(swatch(host, label))
  fireEvent.change(host.querySelector('[aria-label="Hex color"]')!, { target: { value } })
}

describe('Panels', () => {
  test('a panel without a chat surface does not queue a layout measurement', () => {
    const frame = vi.spyOn(globalThis, 'requestAnimationFrame')
    onTestFinished(() => frame.mockRestore())
    renderPanels(s => { s.window.panel = 'settings' })
    expect(frame).not.toHaveBeenCalled()
  })

  test('renders nothing when panel is none', () => {
    const { host } = renderPanels(s => {
      s.window.panel = 'none'
    })
    expect(host.innerHTML).toBe('')
  })

  test.each([['windows', 'Start with Windows'], ['linux', 'Start with Linux']] as const)('%s offers %s', (platform, label) => {
    const { host, calls } = renderPanels(s => {
      s.window.panel = 'settings'
      s.build.platform = platform
    })
    const toggle = within(host).getByLabelText<HTMLInputElement>(label)
    expect(toggle.checked).toBe(true)
    act(() => toggle.click())
    expect(calls).toContainEqual({ command: 'surface', input: { kind: 'startWithSystem', enabled: false } })
  })

  test('a package that cannot start with the system does not offer it', () => {
    const { host } = renderPanels(s => {
      s.window.panel = 'settings'
      s.window.startWithSystem = null
    })
    expect(within(host).queryByLabelText(/^Start with/)).toBeNull()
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

    // A press elsewhere ends the capture, and the next key is ordinary typing
    calls.length = 0
    await act(async () => {
      focusBtn.click()
    })
    await act(async () => {
      host.dispatchEvent(new Event('pointerdown', { bubbles: true }))
    })
    await act(async () => {
      window.dispatchEvent(new KeyboardEvent('keydown', { key: 'h', bubbles: true, cancelable: true }))
    })
    expect(calls.map(c => (c.input as { kind: string }).kind)).toEqual(['begin', 'cancel'])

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

  test('only a key that cannot work has a label', () => {
    const { host } = renderPanels(s => { s.window.panel = 'settings' })
    clickButton(host, 'Keybinds')
    expect([...host.querySelectorAll('.tco-badge')].map(badge => badge.textContent)).toEqual(['conflicting', 'unavailable'])
  })

  test('appearance and notification sliders enforce documented ranges and steps', () => {
    const { host } = renderPanels(s => {
      s.window.panel = 'settings'
    })

    clickButton(host, 'General')
    const specs = () => [...host.querySelectorAll<HTMLInputElement>('input[type="range"]')].map(r => [r.min, r.max, r.step])
    expect(specs()).toEqual([
      ['0', '1', '0.01'],     // New message volume
      ['0', '1', '0.01'],     // Notification volume
      ['5', '120', '1'],      // Auto-hide delay
    ])

    clickButton(host, 'Appearance')
    expect(specs()).toEqual([
      ['0', '1', '0.01'],     // Background Opacity
      ['0.3', '1', '0.01'],   // Text Opacity
      ['0', '1', '0.01'],     // Scanline Intensity
      ['9', '22', '1'],       // Scale (font size)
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
      s.account.canSignIn = false
      s.account.refreshUnsaved = true
    })
    expect(r3.host.textContent).toContain('Sign-in expired. Sign in again.')
    expect(r3.host.textContent).toContain('The overlay uses the account of the Text Chat mod.')
    expect(r3.host.textContent).toContain('Sign-in renewed for this session only.')

    const r4 = renderPanels(s => {
      s.window.panel = 'account'
      s.account.status = 'invalid'
    })
    expect(r4.host.textContent).toContain('Sign-in rejected. Sign in again.')
    expect([...r4.host.querySelectorAll('button')].some(b => b.textContent?.trim() === 'Retry')).toBe(true)

    const unknown = renderPanels(s => {
      s.window.panel = 'account'
      s.account.status = 'unregistered'
      s.account.canSignIn = false
    })
    expect(unknown.host.textContent).toContain('The chat service does not know this account.')
    const steps = [...unknown.host.querySelectorAll('ol li')].map(step => step.textContent)
    expect(steps).toHaveLength(3)
    expect(steps[1]).toContain('verification code')
    expect(steps[1]).toContain('quit the overlay')
    expect(steps[2]).toContain('If it does not, select Retry.')
    expect(steps[2]).toContain('fully close and reopen Fallout 76 after linking')
    expect([...unknown.host.querySelectorAll('button')].some(b => b.textContent?.trim() === 'Retry')).toBe(true)
    clickButton(unknown.host, 'fo76.chat')
    expect(unknown.calls).toContainEqual({ command: 'open_link', input: { kind: 'app', target: { kind: 'register' } } })
    clickButton(unknown.host, 'Get the Text Chat mod')
    expect(unknown.calls).toContainEqual({ command: 'open_link', input: { kind: 'app', target: { kind: 'textchat' } } })

    const r5 = renderPanels(s => {
      s.window.panel = 'account'
      s.account.status = 'signedOut'
      s.account.selected = null
      s.account.canSignIn = false
      s.account.signInFailed = true
    })
    expect(r5.host.textContent).toContain('Signed out of the overlay.')
    expect(r5.host.textContent).not.toContain('Sign in to reconnect.')
    clickButton(r5.host, 'Sign in again')
    expect(r5.calls).toContainEqual({ command: 'account', input: { kind: 'retry' } })
    expect(r5.host.textContent).toContain('Sign-in failed. Try again.')
  })

  test('only a moderator sees the option to stay open', async () => {
    const find = (host: HTMLElement) => [...host.querySelectorAll('label')]
      .find(label => label.textContent === 'Stay open without the game')
    const player = renderPanels(s => { s.window.panel = 'settings' })
    clickButton(player.host, 'General')
    expect(player.host.textContent).not.toMatch(/moderator/i)
    expect(find(player.host)).toBeUndefined()

    const { host, calls } = renderPanels(s => {
      s.window.panel = 'settings'
      s.session.moderator = true
    })
    expect(host.querySelector('.tco-notice')?.textContent).toContain('Connected as PlayerA.')
    await act(async () => find(host)!.click())
    expect(calls).toContainEqual({
      command: 'preferences', input: { kind: 'edit', change: { kind: 'stayOpen', value: true } },
    })
  })

  test('a missing name is entered once and a rejected one is corrected', async () => {
    const missing = renderPanels(s => {
      s.window.panel = 'account'
      s.account.status = 'nameNeeded'
      s.account.nameEntry = ''
      s.account.canSignIn = false
      s.account.selected = { source: 'mod', id: '42' }
    })
    expect(missing.host.textContent).toContain('Enter your in-game name to connect.')
    expect(missing.host.textContent).not.toContain('Sign in with the Text Chat mod in the game.')
    const save = () => [...missing.host.querySelectorAll('button')].find(b => b.textContent?.trim() === 'Save name')!
    expect(save().disabled).toBe(true)
    fireEvent.change(missing.host.querySelector('input[type="text"]')!, { target: { value: ' PlayerA ' } })
    await act(async () => save().click())
    expect(missing.calls).toContainEqual({ command: 'account', input: { kind: 'setName', name: 'PlayerA' } })

    const rejected = renderPanels(s => {
      s.window.panel = 'account'
      s.account.status = 'invalid'
      s.account.nameEntry = 'Wrong'
    })
    expect(rejected.host.querySelector<HTMLInputElement>('input[type="text"]')!.value).toBe('Wrong')
  })

  test('setup wizard can be finished without an account and ends with all settings', async () => {
    const blocked = renderPanels(s => {
      s.window.panel = 'setup'
      Object.assign(s.account, { status: 'none', selected: null, canSignIn: false })
    })
    expect(blocked.host.textContent).toContain('Waiting for your account…')
    clickButton(blocked.host, 'Next')
    expect(blocked.host.textContent).toContain('You can finish linking your account later.')
    clickButton(blocked.host, 'Next')
    expect(blocked.host.textContent).toContain('FINISH')

    const ready = renderPanels(s => {
      s.window.panel = 'setup'
      s.account.status = 'ready'
      s.account.selected = { source: 'service', id: '42' }
    })
    clickButton(ready.host, 'Next')
    clickButton(ready.host, 'Next')
    expect([...ready.host.querySelectorAll('[role="tab"]')].map(tab => tab.textContent))
      .toEqual(['General', 'Keybinds', 'Appearance'])
    await act(async () => {
      clickButton(ready.host, 'FINISH')
    })
    const finishCall = ready.calls.find(c => c.command === 'panel' && (c.input as { kind: string }).kind === 'finish')
    expect(finishCall).toBeDefined()
  })

  test('the setup, which covers the actions menu, offers Quit', async () => {
    const { host, calls } = renderPanels(s => {
      s.window.panel = 'setup'
    })
    await act(async () => clickButton(host, 'Quit'))
    expect(calls).toContainEqual(expect.objectContaining({ command: 'surface', input: { kind: 'quit' } }))
  })

  test('bridge mode is turned on and off on request, also while the game runs', async () => {
    vi.useFakeTimers()
    onTestFinished(() => void vi.useRealTimers())
    let mode: BridgeMode = 'needsMod'
    let isBlocked = true
    const { host, calls } = renderPanels(s => {
      s.window.panel = 'settings'
      s.window.running = true
    }, (command, input) => {
      if (command !== 'bridge_mode') return null as never
      const { kind } = input as Commands['bridge_mode'][0]
      if (kind === 'turnOn') mode = 'on'
      if (kind === 'turnOff' && isBlocked) throw { code: 'storage', owner: null } satisfies Fault
      if (kind === 'turnOff') mode = 'off'
      return mode as never
    })
    const press = (label: string) => act(async () => {
      clickButton(host, label)
    })
    await press('General')
    expect(host.textContent).toContain('It needs Text Chat 7.0 or later.')

    mode = 'off'
    await act(() => vi.advanceTimersByTimeAsync(2000))
    expect(host.textContent).toContain('fully close and reopen Fallout 76 to hide the in-game chat')
    const toggle = () => within(host).getByRole<HTMLInputElement>('checkbox', { name: 'Use bridge mode' })
    expect(toggle().checked).toBe(false)
    await act(async () => { toggle().click() })
    expect(toggle().checked).toBe(true)
    expect(host.textContent).toContain('Bridge mode is on.')
    expect(host.textContent).toContain('Players on the server, including you: 2.')
    await act(async () => { toggle().click() })
    expect(host.querySelector('.tco-inline-err')).not.toBeNull()
    expect(toggle().checked).toBe(true)
    isBlocked = false
    await act(async () => { toggle().click() })
    expect(toggle().checked).toBe(false)
    expect(host.textContent).toContain('Fully close and reopen the game to apply changes.')
    const kinds = calls.filter(c => c.command === 'bridge_mode').map(c => (c.input as { kind: string }).kind)
    expect(kinds).toEqual(['check', 'check', 'turnOn', 'turnOff', 'turnOff'])
  })

  test('a player without an account sees bridge mode only to turn it off', async () => {
    const render = async (mode: BridgeMode) => {
      const panel = renderPanels(s => {
        s.window.panel = 'setup'
        Object.assign(s.account, { status: 'none', selected: null, canSignIn: false })
      }, command => (command === 'bridge_mode' ? mode : null) as never)
      await act(async () => {})
      return panel.host
    }
    const text = (await render('on')).textContent
    expect(text).toContain('look for the verification code in the overlay or the in-game chat')
    expect(text).toContain('the in-game chat hides the next time Fallout 76 starts')
    expect(text).toContain('Fully close and reopen the game to apply changes.')
    expect((await render('off')).textContent).not.toContain('Bridge mode is on.')
  })

  test('the native capture ends after a conflict, when another button starts and when the tab closes', async () => {
    const { host, calls } = renderPanels(s => {
      s.window.panel = 'settings'
    }, (command, input) => {
      if (command === 'binding' && (input as Commands['binding'][0]).kind === 'commit') {
        throw { code: 'conflict', owner: 'toggle' } satisfies Fault
      }
      return null as never
    })
    const press = (label: string) => act(async () => {
      host.querySelector<HTMLButtonElement>(`button[aria-label^="${label} shortcut"]`)!.click()
    })
    const kinds = () => calls.splice(0).filter(c => c.command === 'binding').map(c => (c.input as { kind: string }).kind)
    clickButton(host, 'Keybinds')

    await press('Open chat input')
    await act(async () => {
      window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Delete', bubbles: true, cancelable: true }))
    })
    expect(kinds()).toEqual(['begin', 'commit', 'cancel'])

    await press('Open chat input')
    await press('Open settings')
    expect(host.querySelectorAll('[aria-pressed="true"]')).toHaveLength(1)
    expect(kinds()).toEqual(['begin', 'cancel', 'begin'])

    await act(async () => {
      clickButton(host, 'General')
    })
    expect(kinds()).toEqual(['cancel'])
  })

  test('a second shortcut button waits for the first capture to start and end', async () => {
    let began: () => void = () => {}
    const kinds = () => calls.filter(c => c.command === 'binding').map(c => (c.input as { kind: string }).kind)
    const { host, calls } = renderPanels(s => {
      s.window.panel = 'settings'
    }, (_, input) => (input as { kind: string }).kind === 'begin' && kinds().length === 1
      ? new Promise<never>(resolve => { began = () => resolve(null as never) })
      : null as never)
    const button = (label: string) =>
      host.querySelector<HTMLButtonElement>(`button[aria-label^="${label} shortcut"]`)!
    clickButton(host, 'Keybinds')

    await act(async () => {
      button('Open chat input').click()
    })
    await act(async () => {
      button('Open settings').click()
    })
    expect(kinds()).toEqual(['begin'])

    await act(async () => {
      began()
    })
    expect(kinds()).toEqual(['begin', 'cancel', 'begin'])
    expect(button('Open settings').getAttribute('aria-pressed')).toBe('true')
    expect(button('Open chat input').getAttribute('aria-pressed')).toBe('false')
  })

  test('a rejected edit restores the accepted appearance and keeps the panel open', async () => {
    let reject: () => void = () => {}
    const { host, calls } = renderPanels(s => {
      s.window.panel = 'settings'
      s.preferences.appearance.windowOpacity = 0.9
    }, command => command === 'preferences'
      ? new Promise<never>((_, fail) => { reject = () => fail({ code: 'storage', owner: null } satisfies Fault) })
      : null as never)
    const alpha = () => document.documentElement.style.getPropertyValue('--tco-chrome-alpha')
    clickButton(host, 'Appearance')
    act(() => {
      fireEvent.change(host.querySelector('input[type="range"]')!, { target: { value: '0.2' } })
    })
    expect(alpha()).toBe('0.2')

    await act(async () => {
      clickButton(host, 'CLOSE')
    })
    expect(calls.map(c => c.command)).toEqual(['preferences'])
    await act(async () => reject())
    expect(alpha()).toBe('0.9')
    expect(host.querySelector('[role="alert"]')?.textContent).toContain('Could not save changes.')
    expect(calls.map(c => c.command)).toEqual(['preferences'])
  })

  test('a sound can be heard in its list before the player selects it', async () => {
    const play = vi.fn().mockResolvedValue(undefined)
    const audio = vi.fn(function () { return { play, pause: vi.fn(), volume: 1, currentTime: 0 } })
    vi.stubGlobal('Audio', audio)
    const { host, calls } = renderPanels(s => { s.window.panel = 'settings' })
    clickButton(host, 'General')
    calls.length = 0
    fireEvent.click(within(host).getByRole('button', { name: 'New message sound' }))
    expect(within(host).queryByRole('button', { name: 'Play None' })).toBeNull()
    fireEvent.click(within(host).getByRole('button', { name: 'Play Typewriter' }))
    expect(audio).toHaveBeenCalledWith(expect.stringContaining('typewriter-key'))
    expect(calls).toEqual([])
    await act(async () => { fireEvent.click(within(host).getByRole('option', { name: 'Typewriter' })) })
    expect(calls.map(c => c.input)).toEqual([{ kind: 'edit', change: { kind: 'messageSound', value: 'typewriter-key' } }])
    vi.unstubAllGlobals()
  })

  test('a slider keeps its value until the state holds it', async () => {
    let volume = 0
    const { host, calls, publish } = renderPanels(s => {
      s.window.panel = 'settings'
      volume = s.preferences.notifications.messageVolume
    })
    clickButton(host, 'General')
    calls.length = 0
    const slider = host.querySelector<HTMLInputElement>('input[type="range"]')!
    await act(async () => {
      fireEvent.change(slider, { target: { value: '0.8' } })
      fireEvent.pointerUp(slider)
    })
    expect(calls.map(c => c.input)).toEqual([{ kind: 'edit', change: { kind: 'messageVolume', value: 0.8 } }])
    expect(volume).not.toBe(0.8)
    expect(slider.value).toBe('0.8')

    const set = (value: number) => publish(preferences => { preferences.notifications.messageVolume = value })
    await set(0.8)
    await set(0.3)
    expect(slider.value).toBe('0.3')
  })

  test('the panel sends a slider value that waits when it closes', async () => {
    const { host, calls } = renderPanels(s => { s.window.panel = 'settings' })
    clickButton(host, 'General')
    calls.length = 0
    fireEvent.change(host.querySelector('input[type="range"]')!, { target: { value: '0.8' } })
    await act(async () => { clickButton(host, 'CLOSE') })
    expect(calls.map(c => c.input)).toEqual([
      { kind: 'edit', change: { kind: 'messageVolume', value: 0.8 } }, { kind: 'close' },
    ])
  })

  test('reset defaults supersedes a slider edit waiting to be sent', async () => {
    vi.useFakeTimers()
    try {
      const { host, calls, publish } = renderPanels(s => {
        s.window.panel = 'settings'
        s.preferences.notifications.messageVolume = 0.3
      })
      clickButton(host, 'General')
      const slider = host.querySelector<HTMLInputElement>('input[type="range"]')!
      fireEvent.change(slider, { target: { value: '0.8' } })
      clickButton(host, 'RESET DEFAULTS')
      await act(async () => { clickButton(host, 'Confirm reset') })
      await publish(preferences => { preferences.notifications.messageVolume = 0.5 })
      await act(async () => { await vi.advanceTimersByTimeAsync(401) })
      expect(calls.filter(c => c.command === 'preferences').map(c => c.input)).toEqual([{ kind: 'resetDefaults' }])
      expect(slider.value).toBe('0.5')
    } finally {
      vi.useRealTimers()
    }
  })

  test('a panel shows only its latest failure, outside the part that scrolls', async () => {
    let code: Fault['code'] = 'storage'
    const { host } = renderPanels(s => { s.window.panel = 'settings' }, () => Promise.reject({ code, owner: null } satisfies Fault))
    const alerts = () => [...host.querySelectorAll('.tco-inline-err')]
    clickButton(host, 'Appearance')
    await act(async () => { clickButton(host, 'Reset layout') })
    expect(alerts().map(alert => alert.textContent)).toEqual(['Could not save changes. Check permissions and retry.'])
    expect(alerts()[0].closest('.tco-body')).toBeNull()

    clickButton(host, 'Keybinds')
    expect(alerts()).toEqual([])
    code = 'unavailable'
    await act(async () => { host.querySelector<HTMLElement>('[aria-label="Save position to Preset 1"]')!.click() })
    expect(alerts().map(alert => alert.textContent)).toEqual(['This action is currently unavailable.'])

    clickButton(host, 'RESET DEFAULTS')
    expect(alerts()).toEqual([])
  })

  test('a preset shows what it holds and offers recall and clear only then', () => {
    const { host, calls } = renderPanels(s => {
      s.window.panel = 'settings'
      const { presets } = s.preferences
      presets[0] = { ...presets[0], bounds: null, look: null }
      presets[1] = { ...presets[1], bounds: null, look: { ...s.preferences.appearance, themeId: 'white' } }
    })
    clickButton(host, 'Keybinds')
    const button = (label: string) => host.querySelector<HTMLElement>(`[aria-label="${label}"]`)
    const status = [...host.querySelectorAll('.tco-preset-status')].map(e => e.textContent)
    expect(status[0]).toBe('— unsaved —')
    expect(status[1]).toMatch(/^Look: /)
    expect(button('Recall Preset 1')).toBeNull()
    expect(button('Clear Preset 1')).toBeNull()
    fireEvent.click(button('Save look to Preset 1')!)
    fireEvent.click(button('Recall Preset 2')!)
    fireEvent.click(button('Clear Preset 2')!)
    expect(calls.map(c => c.input)).toEqual([
      { kind: 'saveLook', slot: 1 }, { kind: 'recallPreset', slot: 2 }, { kind: 'clearPreset', slot: 2 },
    ])
  })

  test('the color picker works with the keys and closes before the panel', () => {
    const { host, calls } = renderPanels(s => {
      s.window.panel = 'settings'
      s.preferences.appearance.mentionColor = '#FF0000'
    })
    clickButton(host, 'Appearance')
    fireEvent.click(swatch(host, 'Mention color'))
    const field = host.querySelector<HTMLElement>('.tco-picker-field')!
    expect(document.activeElement).toBe(field)
    fireEvent.keyDown(field, { key: 'ArrowDown' })
    fireEvent.change(host.querySelector('[aria-label="Hue"]')!, { target: { value: '240' } })
    expect(calls.map(c => (c.input as { change: { value: string } }).change.value)).toEqual(['#FA0000', '#0000FA'])
    fireEvent.keyDown(field, { key: 'Escape' })
    expect(host.querySelector('.tco-picker')).toBeNull()
    expect(document.activeElement).toBe(swatch(host, 'Mention color'))
    expect(host.querySelector('.tco-panel')).not.toBeNull()
  })

  test('a gradient is built from a ready one, and only parts that can show it offer it', () => {
    const { host, calls } = renderPanels(s => { s.window.panel = 'settings' })
    clickButton(host, 'Appearance')
    const press = (label: string) => fireEvent.click(host.querySelector(`[aria-label="${label}"]`)!)
    fireEvent.click(swatch(host, 'Timestamps color'))
    expect(host.querySelector('.tco-stops')).toBeNull()
    fireEvent.click(swatch(host, 'Timestamps color'))
    fireEvent.click(swatch(host, 'Lines color'))
    press('Shadows gradient')
    press('Add a color')
    enterColor(host, 'Lines color', '#FFFFFF')
    press('Remove this color')
    press('Remove this color')
    expect(calls.map(c => (c.input as { change: { value: { lines: unknown } } }).change.value.lines)).toEqual([
      ['#1DAE85', '#D635D8'], ['#1DAE85', '#1DAE85', '#D635D8'], ['#1DAE85', '#FFFFFF', '#D635D8'], ['#1DAE85', '#D635D8'], '#D635D8',
    ])
  })

  test('the mention color applies at once and returns to the theme', async () => {
    const { host, calls } = renderPanels(s => {
      s.window.panel = 'settings'
      s.preferences.appearance.mentionColor = '#4A9FE0'
    })
    clickButton(host, 'Appearance')
    expect(swatch(host, 'Mention color').getAttribute('aria-label')).toBe('Mention color: #4A9FE0')
    expect(document.documentElement.style.getPropertyValue('--tco-mention')).toBe('#4A9FE0')
    enterColor(host, 'Mention color', '#ff00aa')
    await act(async () => { host.querySelector<HTMLElement>('[aria-label="Reset mention color"]')!.click() })
    expect(calls.map(c => c.input)).toEqual([
      { kind: 'edit', change: { kind: 'mentionColor', value: '#FF00AA' } },
      { kind: 'edit', change: { kind: 'mentionColor', value: null } },
    ])
  })

  test('a color of a part is edited and reset without the others', async () => {
    const { host, calls } = renderPanels(s => {
      s.window.panel = 'settings'
      s.preferences.appearance.mentionColor = '#4A9FE0'
      s.preferences.appearance.colors = { ownName: '#112233', frame: '#445566' }
    })
    clickButton(host, 'Appearance')
    expect(host.querySelector('[aria-label="Reset tabs color"]')).toBeNull()
    enterColor(host, 'Your name color', 'ff00a')
    enterColor(host, 'Your name color', 'ff00aa')
    await act(async () => { host.querySelector<HTMLElement>('[aria-label="Reset frame color"]')!.click() })
    await act(async () => { clickButton(host, 'Reset all colors') })
    expect(calls.map(c => c.input)).toEqual([
      { kind: 'edit', change: { kind: 'colors', value: { ownName: '#FF00AA', frame: '#445566' } } },
      { kind: 'edit', change: { kind: 'colors', value: { ownName: '#112233' } } },
      { kind: 'edit', change: { kind: 'colors', value: {} } },
      { kind: 'edit', change: { kind: 'mentionColor', value: null } },
    ])
  })

  test.each(['settings', 'setup'] as const)('the %s panel takes the scale of the chat', panel => {
    const { host } = renderPanels(s => {
      s.window.panel = panel
      s.preferences.appearance.fontSize = 21
    })
    const { style } = host.querySelector<HTMLElement>('.tco-panel')!
    expect(style.getPropertyValue('--tco-panel-zoom')).toBe('1.5')
  })

  test('a channel without its own color shows the default of the Text Chat mod', () => {
    const { host } = renderPanels(s => { s.window.panel = 'settings' })
    clickButton(host, 'Appearance')
    expect(swatch(host, 'Clan channel color').getAttribute('aria-label')).toBe('Clan channel color: #CEB1E2')
  })
})
