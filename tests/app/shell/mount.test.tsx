// @vitest-environment jsdom
import { act, fireEvent, screen, within, waitFor } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { afterEach, beforeEach, expect, test, vi } from 'vitest'
import { createFake, type Fake } from '../fake/backend'
import { state } from '../ipc/fixtures'
import type { Row, State } from '../../../src/ipc/types'
import { mount } from '../../../src/shell/mount'

let fake: Fake
let unmount: () => void
const resizes = new Set<() => void>()

beforeEach(async () => {
  resizes.clear()
  vi.stubGlobal('ResizeObserver', class {
    constructor(private notify: () => void) { resizes.add(notify) }
    observe() {}
    disconnect() { resizes.delete(this.notify) }
  })
  document.body.innerHTML = '<div id="root"></div>'
  fake = createFake(20)
  vi.spyOn(fake.backend, 'call')
  await act(async () => { unmount = mount(fake.backend) })
})
afterEach(() => {
  act(unmount)
  vi.restoreAllMocks()
  vi.unstubAllGlobals()
})

const composer = (channel = 'Global') => screen.getByRole('textbox', { name: `Message to ${channel}` })
function layRows(height: () => number) {
  vi.spyOn(HTMLElement.prototype, 'offsetHeight', 'get').mockImplementation(height)
  vi.spyOn(HTMLElement.prototype, 'offsetTop', 'get').mockImplementation(function (this: HTMLElement) {
    return Number(this.dataset.key ?? 0) * height()
  })
}
const calls = (command: string) =>
  vi.mocked(fake.backend.call).mock.calls.filter(([name]) => name === command).map(([, input]) => input)

test('Enter sends once, clears the composer and leaves the focus to Rust', async () => {
  const user = userEvent.setup()
  await user.type(composer(), 'hello{Enter}')
  await waitFor(() => expect(composer()).toHaveProperty('value', ''))
  expect(calls('submit')).toMatchObject([{ text: 'hello', view: { kind: 'channel', id: 1 } }])
  expect(calls('surface')).toEqual([])
})

test('only the body of a channel command counts towards the limit', async () => {
  const user = userEvent.setup()
  const text = `/g ${'a'.repeat(300)}`
  await act(async () => { fireEvent.input(composer(), { target: { value: text } }) })
  expect(screen.getByText('300/300')).toBeTruthy()
  await user.type(composer(), '{Enter}')
  expect(calls('submit')).toMatchObject([{ text }])
  await waitFor(() => expect(composer()).toHaveProperty('value', ''))
})

test('Enter completes a suggestion instead of sending', async () => {
  const user = userEvent.setup()
  await user.type(composer(), '/hid{Enter}')
  expect(composer()).toHaveProperty('value', '/hide ')
  expect(calls('submit')).toEqual([])
})

test('a rejected message stays in the composer and shows the reason', async () => {
  const user = userEvent.setup()
  await act(async () => fake.set('session', { phase: 'backoff', problem: 'transport' }))
  await act(async () => fake.set('chat', { view: { kind: 'channel', id: 5 } }))
  await user.type(composer('Clan'), 'hello{Enter}')
  await waitFor(() => expect(calls('submit')).toHaveLength(1))
  expect(composer('Clan')).toHaveProperty('value', 'hello')
  expect(screen.getByRole('status').textContent).toBe('Not sent. This channel needs a connection.')
})

test('a panel closes open popups, holds the focus and gives it back', async () => {
  const user = userEvent.setup()
  const opener = screen.getByRole('button', { name: 'Overlay actions' })
  await user.click(opener)
  await user.click(screen.getByRole('menuitem', { name: 'Settings' }))
  const panel = screen.getByRole('dialog', { name: 'Settings' })
  expect(document.activeElement).toBe(panel)
  await user.tab({ shift: true })
  expect(document.activeElement?.textContent).toBe('CLOSE')
  await user.tab()
  expect(document.activeElement).toBe(screen.getByRole('button', { name: 'Close settings' }))
  await user.keyboard('{Escape}')
  await waitFor(() => expect(document.activeElement).toBe(opener))

  await user.click(opener)
  await act(async () => fake.set('window', { panel: 'account' }))
  expect(screen.queryByRole('menu')).toBeNull()
})

test('a panel gives the focus to the composer when its opener is gone', async () => {
  const user = userEvent.setup()
  await act(async () => fake.set('account', { status: 'none', selected: null, canSignIn: false }))
  await user.click(screen.getByRole('button', { name: 'Show steps' }))
  await act(async () => fake.set('account', { status: 'ready', selected: { source: 'mod', id: '42' } }))
  await user.keyboard('{Escape}')
  expect(document.activeElement).toBe(composer())
})

test('channels that do not fit open from one button, which shows what waits in them', async () => {
  const user = userEvent.setup()
  const row = document.querySelector('.tabs')!
  const more = document.querySelector('.more')!
  const slot = more.parentElement!
  expect(slot.className).toContain('collapsed')
  vi.spyOn(HTMLElement.prototype, 'getBoundingClientRect').mockImplementation(function (this: HTMLElement) {
    return new DOMRect(0, 0, this === row ? 180 : this === slot ? 20 : 50, 20)
  })
  await act(async () => fake.arrive(1, { channel: 3 }))
  await act(async () => fake.set('chat', { view: { kind: 'combined' }, dots: [3], mentions: [], unread: [] }))
  expect([...document.querySelectorAll('.tab-slot:not(.collapsed)')].map(tab => tab.textContent)).toEqual(['All', 'Global', 'Server', '⋯'])
  expect(more.querySelector('.dot')).toBeTruthy()
  await act(async () => fake.set('chat', { mentions: [fake.rows().at(-1)!.key] }))
  expect(more.querySelector('.badge')?.textContent).toBe('1')
  await user.click(more)
  await user.click(screen.getByRole('menuitem', { name: /Trade/ }))
  expect(calls('navigate')).toContainEqual({ kind: 'select', view: { kind: 'channel', id: 3 } })
  expect([...document.querySelectorAll('.tab-slot:not(.collapsed)')].map(tab => tab.textContent)).toEqual(['All', 'Global', '1Trade', '⋯'])
})

test('a mention badge jumps even when its channel is in the overflow menu', async () => {
  const user = userEvent.setup()
  const row = document.querySelector('.tabs')!
  const more = document.querySelector('.more')!
  const slot = more.parentElement!
  vi.spyOn(HTMLElement.prototype, 'getBoundingClientRect').mockImplementation(function (this: HTMLElement) {
    return new DOMRect(0, 0, this === row ? 180 : this === slot ? 20 : 50, 20)
  })
  await act(async () => fake.arrive(1, { channel: 3 }))
  const key = fake.rows().at(-1)!.key
  await act(async () => fake.set('chat', { view: { kind: 'combined' }, mentions: [key] }))
  await user.click(more)
  await user.click(screen.getByRole('menuitem', { name: /Trade/ }).querySelector('.badge')!)
  expect(calls('navigate')).toEqual([{ kind: 'jump', key }])
  expect(screen.queryByRole('menu')).toBeNull()
})

test('the menu of hidden channels stays closed after all channels fitted again', async () => {
  const user = userEvent.setup()
  const row = document.querySelector('.tabs')!
  const more = document.querySelector('.more')!
  const slot = more.parentElement!
  let width = 180
  vi.spyOn(HTMLElement.prototype, 'getBoundingClientRect').mockImplementation(function (this: HTMLElement) {
    return new DOMRect(0, 0, this === row ? width : this === slot ? 20 : 50, 20)
  })
  const measure = (next: number) => act(async () => {
    width = next
    fake.set('chat', { view: next === 180 ? { kind: 'combined' } : { kind: 'channel', id: 1 } })
  })
  await measure(180)
  await user.click(more)
  expect(screen.getByRole('menu', { name: 'More channels' })).toBeTruthy()
  await measure(2000)
  expect(screen.queryByRole('menu')).toBeNull()
  await measure(180)
  expect(slot.className).not.toContain('collapsed')
  expect(screen.queryByRole('menu')).toBeNull()
})

test('the first key press on a tab after a drag selects it', async () => {
  const user = userEvent.setup()
  const [list, global, trade] = ['.tabs', '[data-tab="1"] button', '[data-tab="3"] button'].map(name => document.querySelector<HTMLElement>(name)!)
  list.setPointerCapture = () => {}
  const at = (clientX: number) => ({ clientX, button: 0, buttons: 1, bubbles: true })
  await act(async () => {
    fireEvent(global, new MouseEvent('pointerdown', at(0)))
    fireEvent(list, new MouseEvent('pointermove', at(20)))
    fireEvent(list, new MouseEvent('pointerup', at(20)))
  })
  trade.focus()
  await user.keyboard('{Enter}')
  expect(calls('navigate')).toContainEqual({ kind: 'select', view: { kind: 'channel', id: 3 } })
})

test('the overlay stays usable around an open panel', async () => {
  const user = userEvent.setup()
  await act(async () => fake.set('window', { panel: 'settings' }))
  await user.click(document.querySelector('[data-tab="3"] button')!)
  expect(calls('navigate')).toContainEqual({ kind: 'select', view: { kind: 'channel', id: 3 } })

  await user.click(composer('Trade'))
  await user.keyboard('hello')
  expect(composer('Trade')).toHaveProperty('value', 'hello')
  await user.keyboard('{Escape}')
  expect(calls('surface')).toContainEqual({ kind: 'returnFocus' })
  expect(calls('panel')).toEqual([])

  const header = document.querySelector<HTMLElement>('.channel-row')!
  header.setPointerCapture = () => {}
  await act(async () => { fireEvent(header, new MouseEvent('pointerdown', { button: 0, bubbles: true, cancelable: true })) })
  expect(calls('gesture')).toContainEqual({ kind: 'begin', edge: 'drag' })
})

test.each(['.drag-handle', '[data-tab="1"]'])('%s moves the window', async name => {
  const area = document.querySelector<HTMLElement>(name)!
  area.setPointerCapture = () => {}
  await act(async () => { fireEvent(area, new MouseEvent('pointerdown', { button: 0, bubbles: true, cancelable: true })) })
  expect(calls('gesture')).toEqual([{ kind: 'begin', edge: 'drag' }])
})

test('a drag ends when the panel under the pointer closes', async () => {
  await act(async () => fake.set('window', { panel: 'settings' }))
  const head = document.querySelector<HTMLElement>('.tco-head')!
  head.setPointerCapture = () => {}
  vi.mocked(fake.backend.call).mockResolvedValue('captured')
  await act(async () => { fireEvent(head, new MouseEvent('pointerdown', { button: 0, bubbles: true, cancelable: true })) })
  expect(calls('gesture')).toEqual([{ kind: 'begin', edge: 'drag' }])
  await act(async () => fake.set('window', { panel: 'none' }))
  expect(head.isConnected).toBe(false)
  // The browser reports the lost capture of a removed element on the document.
  await act(async () => { fireEvent(document, new MouseEvent('lostpointercapture')) })
  expect(calls('gesture')).toEqual([{ kind: 'begin', edge: 'drag' }, { kind: 'cancel' }])
})

function pointer(type: string, pointerId: number, target: HTMLElement | Document, time = 100) {
  const event = new MouseEvent(type, { button: 0, bubbles: true, cancelable: true })
  Object.defineProperties(event, { pointerId: { value: pointerId }, timeStamp: { value: time } })
  fireEvent(target, event)
}

test('an early first drag waits for cancellation of its own pointer', async () => {
  const area = document.querySelector<HTMLElement>('.channel-row')!
  area.setPointerCapture = () => {}
  vi.mocked(fake.backend.call).mockResolvedValue('captured')
  await act(async () => pointer('pointerdown', 1, area))
  expect(calls('surface')).toEqual([])
  expect(calls('gesture')).toEqual([{ kind: 'begin', edge: 'drag' }])
  pointer('lostpointercapture', 2, document)
  expect(calls('gesture')).toHaveLength(1)
  pointer('pointercancel', 1, area)
  expect(calls('gesture')).toEqual([{ kind: 'begin', edge: 'drag' }, { kind: 'cancel' }])
})

test('a drag whose release was lost gives way to the next press of its pointer', async () => {
  const area = document.querySelector<HTMLElement>('.channel-row')!
  area.setPointerCapture = () => {}
  vi.mocked(fake.backend.call).mockResolvedValue('captured')
  const begin = { kind: 'begin', edge: 'drag' }
  await act(async () => pointer('pointerdown', 1, area))
  await act(async () => pointer('pointerdown', 2, area, 1000))
  expect(calls('gesture')).toEqual([begin])
  await act(async () => pointer('pointerdown', 1, area, 2000))
  expect(calls('gesture')).toEqual([begin, { kind: 'cancel' }, begin])
  pointer('pointerup', 1, area)
  expect(calls('gesture').at(-1)).toEqual({ kind: 'end' })
})

test('all channels send to Global and say so', async () => {
  const user = userEvent.setup()
  await act(async () => fake.set('chat', { view: { kind: 'combined' } }))
  await user.type(composer(), 'hello')
  expect(screen.getByText('To Global')).toBeTruthy()
  await user.keyboard('{Enter}')
  await waitFor(() => expect(calls('submit')).toMatchObject([{ text: 'hello', view: { kind: 'combined' } }]))
})

test('relay text never becomes markup', async () => {
  await act(async () => fake.arrive(1, {
    channel: 1, tag: '<svg></svg>', sender: '<i>x</i>', spans: [{ kind: 'text', value: '<img src=x>' }],
  }))
  expect(document.querySelector('.feed img, .feed i')).toBeNull()
  expect(screen.getByText('<svg></svg>')).toBeTruthy()
  expect(screen.getByRole('log').textContent).toContain('<img src=x>')
})

test('donor characters become icons in an alert and stay text in chat', async () => {
  await act(async () => {
    fake.set('chat', { view: { kind: 'channel', id: 1 } })
    fake.arrive(1, { channel: 2, spans: [{ kind: 'text', value: 'Flair: ¬ gear, » star' }] })
    fake.arrive(1, { channel: 1, spans: [{ kind: 'text', value: '» 5 µ' }] })
  })
  const bodies = [...document.querySelectorAll('.row .body')].slice(-2)
  expect(within(bodies[0] as HTMLElement).getAllByRole('img').map(icon => icon.getAttribute('aria-label'))).toEqual(['Donor 1', 'Donor 2'])
  expect(bodies[0].textContent).toBe('Flair:  gear,  star')
  expect(bodies[1].textContent).toBe('» 5 µ')
})

test('only whole donor tags become icons and other flair keeps its brackets', async () => {
  const donors = [...'¬»¹´«µ·¸º']
  await act(async () => {
    fake.feed([], fake.rows().map(row => row.key))
    for (const tag of [...donors, 'A¬B', '[MOD]']) fake.arrive(1, { channel: 1, tag })
  })
  const icons = screen.getAllByRole('img', { name: /^Donor / })
  expect(icons.map(icon => icon.getAttribute('aria-label'))).toEqual(donors.map((_, i) => `Donor ${i + 1}`))
  expect(new Set(icons.map(icon => icon.style.maskPosition)).size).toBe(9)
  expect(screen.getByText('A¬B')).toBeTruthy()
  expect(screen.getByText('[MOD]')).toBeTruthy()
})

test('a moderator sees the tag on own messages that came without one', async () => {
  await act(async () => {
    fake.feed([], fake.rows().map(row => row.key))
    for (const [sender, tag] of [['PlayerA', null], ['PlayerA', 'Overseer'], ['Peer', null]] as const) {
      fake.arrive(1, { channel: 1, sender, tag })
    }
    fake.set('account', { name: 'PlayerA' })
    fake.set('session', { phase: 'connected', moderator: false })
  })
  const tags = () => [...document.querySelectorAll('.row')].map(row => row.querySelector('.tag')?.textContent)
  expect(tags()).toEqual([undefined, 'Overseer', undefined])
  await act(async () => fake.set('session', { moderator: true }))
  expect(tags()).toEqual(['[MOD]', 'Overseer', undefined])
  await act(async () => {
    fake.set('chat', { view: { kind: 'whisper', peer: 'Peer' } })
    fake.arrive(1, { channel: 8, sender: 'PlayerA', tag: null, peer: 'Peer' })
  })
  expect(tags()).toEqual([undefined])
})

test('an Alert with a named sender only offers Copy Message', async () => {
  await act(async () => fake.arrive(1, { channel: 2, sender: 'SYSTEM', peer: null }))
  const row = [...document.querySelectorAll('.row')].at(-1)!
  expect(row.querySelector('.sender')?.textContent).toBe('System:')
  fireEvent.contextMenu(row)
  expect(screen.getAllByRole('menuitem').map(item => item.textContent)).toEqual(['Copy Message'])
})

test('a moderator action writes its command into the composer and sends nothing', async () => {
  const items = () => screen.getAllByRole('menuitem').map(item => item.textContent)
  const open = () => fireEvent.contextMenu([...document.querySelectorAll('.row')].at(-1)!)
  await act(async () => fake.arrive(1, { channel: 1, sender: 'Player B', peer: null }))
  open()
  expect(items()).not.toContain('Mute…')
  await userEvent.keyboard('{Escape}')
  await act(async () => fake.set('session', { moderator: true }))
  const input = () => document.querySelector<HTMLTextAreaElement>('[data-composer]')!
  await userEvent.type(input(), 'half')
  open()
  await userEvent.click(screen.getByRole('menuitem', { name: 'Mute…' }))
  expect(input().value).toBe('/mute "Player B" ')
  expect(calls('submit')).toEqual([])
  await userEvent.clear(input())
  expect(input().value).toBe('half')
  await act(async () => fake.arrive(1, { channel: 1, sender: 'Player" B', peer: null }))
  open()
  expect(items()).not.toContain('Mute…')
})

test('an own message offers no action against the player', async () => {
  await act(async () => {
    fake.set('account', { name: 'PlayerA' })
    fake.set('session', { moderator: true })
    fake.arrive(1, { channel: 1, sender: 'playera', peer: null })
  })
  fireEvent.contextMenu([...document.querySelectorAll('.row')].at(-1)!)
  expect(screen.getAllByRole('menuitem').map(item => item.textContent))
    .toEqual(['Reply', 'Copy Message', 'Copy Username'])
})

test('the setup goes on by itself once the account of the mod appears', async () => {
  await act(async () => {
    fake.set('account', { selected: null, status: 'none', canSignIn: false })
    fake.set('window', { panel: 'setup' })
  })
  expect(screen.getByText('Waiting for your account…')).toBeTruthy()
  await act(async () => fake.set('account', { selected: { source: 'mod', id: '42' }, status: 'ready' }))
  const page = () => screen.getByRole('group', { name: 'Setup pages' }).querySelector('span')?.textContent
  expect(page()).toBe('Bridge mode')
  await userEvent.click(screen.getByRole('button', { name: 'Previous page' }))
  expect(page()).toBe('Account')
  await act(async () => fake.set('window', { panel: 'none' }))
})

test('the bridge registration code replaces the sign-in instructions while available', async () => {
  const user = userEvent.setup()
  await act(async () => fake.set('account', {
    selected: null, status: 'none', canSignIn: false, registrationCode: null,
  }))
  const guidance = 'Link your Fallout 76 account to start chatting.'
  expect(screen.getByText(guidance)).toBeTruthy()
  expect(screen.getByRole('button', { name: 'Show steps' })).toBeTruthy()

  await act(async () => fake.set('account', {
    selected: null, status: 'registering', canSignIn: false, registrationCode: '<sample>',
  }))
  expect(screen.getByText('<sample>')).toBeTruthy()
  expect(screen.queryByText(guidance)).toBeNull()
  expect(screen.queryByRole('dialog')).toBeNull()
  await user.click(screen.getByRole('button', { name: 'Open registration page' }))
  expect(calls('open_link')).toEqual([{ kind: 'app', target: { kind: 'register' } }])
  await act(async () => fake.set('account', { status: 'none', registrationCode: null }))
  expect(screen.queryByText('<sample>')).toBeNull()
  expect(screen.getByText(guidance)).toBeTruthy()
  expect(screen.getByRole('button', { name: 'Show steps' })).toBeTruthy()
})

test('the player colors the help text and the line above the input', async () => {
  const { appearance } = state.preferences
  const paint = (colors: object) => act(async () => fake.set('preferences', { appearance: { ...appearance, colors } }))
  const { style } = document.documentElement
  await paint({ helpText: ['#7BCCE5', '#F4AEC8'], inputLine: '#E22016' })
  expect(document.querySelectorAll('.hints .letters')).toHaveLength(2)
  expect(style.getPropertyValue('--tco-input-line-stops')).toBe('#E22016,#E22016')
  await paint({ helpText: '#F4AEC8', inputIcons: '#7BCCE5', unreadDots: '#50C878', badges: '#E22016' })
  expect(style.getPropertyValue('--tco-unread')).not.toBe('')
  expect(style.getPropertyValue('--tco-badge')).not.toBe('')
  expect(style.getPropertyValue('--tco-input-icons')).not.toBe('')
  expect(document.querySelector('.hints .letters')).toBeNull()
  expect(style.getPropertyValue('--tco-help')).not.toBe('')
  await paint({})
  expect(style.getPropertyValue('--tco-help')).toBe('')
})

test('a right click opens the text menu inside a panel', async () => {
  await act(async () => fake.set('window', { panel: 'settings' }))
  fireEvent.contextMenu(document.querySelector('.tco-line')!)
  expect(screen.getByRole('menuitem', { name: 'Select all' })).toBeTruthy()
  await act(async () => fake.set('window', { panel: 'none' }))
})

test('Message opens the exact whisper peer even when its display name has no directional marks', async () => {
  const peer = 'Player\u200e B'
  await act(async () => fake.set('chat', { view: { kind: 'whisper', peer } }))
  await act(async () => fake.arrive(1, { channel: 8, sender: 'Player B', peer }))
  const row = [...document.querySelectorAll('.row')].at(-1)!
  fireEvent.contextMenu(row)
  await userEvent.click(screen.getByRole('menuitem', { name: 'Message' }))
  expect(calls('navigate')).toEqual([{ kind: 'select', view: { kind: 'whisper', peer } }])
})

test('a pending clipboard write cannot close a newer row menu', async () => {
  const user = userEvent.setup()
  const clipboard = navigator.clipboard
  let finishCopy = () => {}
  vi.spyOn(clipboard, 'writeText').mockReturnValue(new Promise<void>(resolve => { finishCopy = resolve }))
  const [first, second] = [...document.querySelectorAll('.row')]
  fireEvent.contextMenu(first)
  await user.click(screen.getByRole('menuitem', { name: 'Copy Message' }))
  fireEvent.contextMenu(second)
  vi.useFakeTimers()
  try {
    await act(async () => { finishCopy() })
    await act(async () => { await vi.advanceTimersByTimeAsync(1201) })
    expect(screen.queryByRole('menu', { name: 'Message' })).not.toBeNull()
    expect(screen.queryByRole('menuitem', { name: 'Copy Message' })).not.toBeNull()
  } finally {
    vi.useRealTimers()
  }
})

test('switching accounts closes the previous account’s row menu', async () => {
  fireEvent.contextMenu(document.querySelector('.row')!)
  expect(screen.queryByRole('menu', { name: 'Message' })).not.toBeNull()
  await act(async () => fake.snapshot('2'))
  expect(screen.queryByRole('menu', { name: 'Message' })).toBeNull()
})

test('whispers show an Alert even when the feed update removes all previous rows', async () => {
  await act(async () => fake.set('chat', { view: { kind: 'inbox' } }))
  const previous = fake.rows()
  const alert: Row = { ...previous[0], key: '21', channel: 2, playback: false,
    spans: [{ kind: 'text', value: 'A new alert' }] }
  await act(async () => fake.feed([alert], previous.map(row => row.key)))
  expect(document.querySelector('.notice-toast')?.textContent).toBe('A new alert')
})

test('a sound that is muted or none does not load a player, and each cue has its own', async () => {
  const play = vi.fn().mockResolvedValue(undefined)
  const audio = vi.fn(function () { return { play, pause: vi.fn(), volume: 1, currentTime: 0 } })
  vi.stubGlobal('Audio', audio)
  const cue = (kind: 'message' | 'notification', change: Partial<State['preferences']['notifications']>) => act(async () => {
    fake.set('preferences', { notifications: { ...state.preferences.notifications, ...change } })
    fake.act({ kind: 'sound', cue: kind })
  })
  await cue('notification', { notificationVolume: 0 })
  await cue('message', { messageSound: 'none' })
  expect(audio).not.toHaveBeenCalled()
  await cue('notification', { notificationVolume: 0.25 })
  await cue('notification', { notificationVolume: 0.25 })
  await cue('message', { messageSound: 'bottle-cap' })
  expect(audio.mock.calls.flat()).toEqual([expect.stringContaining('terminal-confirm'), expect.stringContaining('bottle-cap')])
  expect(play).toHaveBeenCalledTimes(3)
})

test('the relay colors a name before the player does, who tells own from other names', async () => {
  const names = () => [...document.querySelectorAll<HTMLElement>('.feed .sender')].slice(-4)
    .map(name => [name.textContent, name.style.getPropertyValue('--tint')])
  const colors = (value: State['preferences']['appearance']['colors']) => act(async () =>
    fake.set('preferences', { appearance: { ...state.preferences.appearance, colors: value } }))
  await act(async () => fake.set('chat', { view: { kind: 'whisper', peer: 'PlayerB' } }))
  const row = { channel: 8, peer: 'PlayerB', color: null }
  await act(async () => {
    fake.arrive(1, { ...row, sender: 'PlayerB' })
    fake.arrive(1, { ...row, sender: 'PlayerA' })
  })
  await colors({ otherNames: '#4A9FE0', ownName: '#FF6644' })
  expect(names()).toEqual([['PlayerB:', 'rgb(74 159 224)'], ['to PlayerB:', 'rgb(74 159 224)']])

  await act(async () => fake.set('chat', { view: { kind: 'channel', id: 1 } }))
  await act(async () => {
    for (const color of [null, '#50C878']) {
      fake.arrive(1, { channel: 1, sender: 'PlayerB', color })
      fake.arrive(1, { channel: 1, sender: 'playera', color })
    }
  })
  const sent = [['PlayerB:', 'rgb(80 200 120)'], ['playera:', 'rgb(80 200 120)']]
  expect(names()).toEqual([['PlayerB:', 'rgb(74 159 224)'], ['playera:', 'rgb(255 102 68)'], ...sent])
  await colors({ ownName: '#000000', background: '#FFFFFF' })
  expect(names().slice(1)).toEqual([['playera:', 'rgb(0 0 0)'], ['PlayerB:', 'rgb(52 130 78)'], ['playera:', 'rgb(52 130 78)']])
  await colors({})
})

test('a gradient colors each letter and leaves the text whole', async () => {
  const colors = { otherNames: ['#FF0000', '#FFFFFF'], tabs: ['#FF0000', '#FFFFFF'], selectedTab: '#FFFFFF' }
  await act(async () => {
    fake.set('preferences', { appearance: { ...state.preferences.appearance, colors } })
    fake.arrive(1, { channel: 1, sender: 'Peer', peer: null, color: null })
  })
  const name = [...document.querySelectorAll('.feed .sender')].at(-1)!
  expect([name.textContent, name.querySelectorAll('.letters > span').length]).toEqual(['Peer:', 4])
  expect(screen.getByRole('button', { name: 'Global' }).querySelector('.letters')).toBeNull()
  expect(screen.getByRole('button', { name: 'Event' }).querySelectorAll('.letters > span').length).toBe(5)
  await act(async () => fake.set('preferences', { appearance: { ...state.preferences.appearance, colors: {} } }))
})

test('a message shows only the styles that Rust read from its markup', async () => {
  const none = { bold: false, italic: false, underline: false, color: null }
  document.documentElement.style.setProperty('--tco-mention', '#18ff62')
  await act(async () => fake.arrive(1, {
    channel: 1, msgColor: '#FF6644', spans: [
      { kind: 'text', value: 'a', style: { ...none, bold: true, color: { rgb: '#50C878' } } },
      { kind: 'text', value: 'b', style: { ...none, italic: true, underline: true, color: 'mention' } },
    ],
  }))
  const body = [...document.querySelectorAll<HTMLElement>('.feed .body')].at(-1)!
  const look = (element: HTMLElement) => [element.className, element.style.getPropertyValue('--tint')]
  expect([body, ...body.querySelectorAll('span')].map(look)).toEqual([
    ['body tint', 'rgb(255 102 68)'],
    ['bold tint', 'rgb(80 200 120)'],
    ['italic underline tint', 'rgb(24 255 98)'],
  ])
  document.documentElement.style.removeProperty('--tco-mention')
})

test('a feed that fits again follows the newest rows', async () => {
  const feed = screen.getByRole('log')
  let height = 400
  Object.defineProperties(feed, { clientHeight: { get: () => height }, scrollHeight: { value: 2000 } })
  const resized = () => act(async () => resizes.forEach(notify => notify()))
  await act(async () => {
    fireEvent.wheel(feed, { deltaY: -62 })
    fireEvent.scroll(feed)
    fake.arrive(1, { channel: 1, peer: null })
  })
  const newest = () => screen.queryByRole('button', { name: /^New messages/ })
  height = 1000
  await resized()
  expect(newest()).not.toBeNull()
  height = 2000
  await resized()
  expect(newest()).toBeNull()
})

test('the wheel leaves the newest rows in small steps, and only a return follows them again', async () => {
  const feed = screen.getByRole('log')
  Object.defineProperties(feed, { clientHeight: { value: 400 }, scrollHeight: { value: 2000 } })
  const wheel = (deltaY: number, scrollTop: number) => act(async () => {
    fireEvent.wheel(feed, { deltaY })
    feed.scrollTop = scrollTop
    fireEvent.scroll(feed)
  })
  const newest = () => screen.queryByRole('button', { name: /^New messages/ })
  await wheel(100, 1600)
  await wheel(-62, 1580)
  expect(newest()).toBeNull()
  await act(async () => fake.arrive(1, { channel: 1, peer: null }))
  expect(feed.scrollTop).toBe(1580)
  await act(async () => newest()!.click())
  expect(feed.scrollTop).toBe(2000)
  expect(newest()).toBeNull()
  await wheel(-62, 1580)
  await wheel(-62, 900)
  await wheel(62, 1590)
  await act(async () => fake.arrive(1))
  expect(feed.scrollTop).toBe(2000)
  await wheel(-62, 1580)
  await act(async () => { fireEvent.wheel(feed, { deltaY: 62 }) })
  await act(async () => fake.arrive(1))
  expect(feed.scrollTop).toBe(2000)
})

test('any scroll of the player leaves the newest rows, and a return to the end follows them', async () => {
  const feed = screen.getByRole('log')
  Object.defineProperties(feed, { clientHeight: { value: 400 }, scrollHeight: { value: 2000 } })
  const scroll = (scrollTop: number) => act(async () => {
    feed.scrollTop = scrollTop
    fireEvent.scroll(feed)
  })
  await scroll(1600)
  await scroll(1590)
  await act(async () => fake.arrive(1))
  expect(feed.scrollTop).toBe(1590)
  await scroll(1600)
  await act(async () => fake.arrive(1))
  expect(feed.scrollTop).toBe(2000)
  await act(async () => { fireEvent.scroll(feed) })
  await act(async () => fake.arrive(1))
  expect(feed.scrollTop).toBe(2000)
})

test('a row that arrives in the frame of a drag does not take the player back to the end', async () => {
  let content = 2000
  const feed = screen.getByRole('log')
  Object.defineProperties(feed, { clientHeight: { value: 400 }, scrollHeight: { get: () => content } })
  fireEvent.pointerDown(feed.firstElementChild!)
  content = 2020
  feed.scrollTop = 1500
  await act(async () => { fireEvent.scroll(feed) })
  await act(async () => fake.arrive(1))
  expect(feed.scrollTop).toBe(1500)
  fireEvent.pointerUp(feed)
})

test('a press without a release does not end following', async () => {
  let content = 2000
  const feed = screen.getByRole('log')
  Object.defineProperties(feed, { clientHeight: { value: 400 }, scrollHeight: { get: () => content } })
  fireEvent.pointerDown(feed.firstElementChild!)
  await act(async () => fake.arrive(1))
  content = 2500
  await act(async () => { fireEvent.scroll(feed) })
  await act(async () => fake.arrive(1))
  expect(feed.scrollTop).toBe(2500)
})

test('a scrollbar jump all the way to the top leaves bottom following', async () => {
  const feed = screen.getByRole('log')
  Object.defineProperties(feed, { clientHeight: { value: 400 }, scrollHeight: { value: 2000 } })
  await act(async () => {
    feed.scrollTop = 1600
    fireEvent.scroll(feed)
    fireEvent.pointerDown(feed)
    feed.scrollTop = 0
    fireEvent.scroll(feed)
    fireEvent.pointerUp(feed)
  })
  await act(async () => fake.arrive(1))
  expect(feed.scrollTop).toBe(0)
})

test('the last snap of a scroll to the end keeps following', async () => {
  const feed = screen.getByRole('log')
  Object.defineProperties(feed, { clientHeight: { value: 400 }, scrollHeight: { value: 2000 } })
  const scroll = (scrollTop: number) => act(async () => {
    feed.scrollTop = scrollTop
    fireEvent.scroll(feed)
  })
  await scroll(900)
  await act(async () => { fireEvent.wheel(feed, { deltaY: 100 }) })
  await scroll(1600)
  await scroll(1599.2)
  await act(async () => fake.arrive(1))
  expect(feed.scrollTop).toBe(2000)
})

test('nothing moves the feed behind a panel', async () => {
  layRows(() => 100)
  const feed = screen.getByRole('log')
  Object.defineProperties(feed, { clientHeight: { value: 400 }, scrollHeight: { value: 2000 } })
  const scroll = (scrollTop: number) => act(async () => {
    feed.scrollTop = scrollTop
    fireEvent.scroll(feed)
  })
  await scroll(1600)
  await act(async () => fake.set('window', { panel: 'settings' }))
  await scroll(700)
  expect(feed.scrollTop).toBe(2000)
  await act(async () => fake.set('window', { panel: 'none' }))
  await scroll(700)
  await act(async () => fake.set('window', { panel: 'settings' }))
  await scroll(300)
  expect(feed.scrollTop).toBe(700)
})

test('the place of the player holds after a jump and after a long scroll while the oldest rows leave', async () => {
  const height = 20
  vi.spyOn(HTMLElement.prototype, 'offsetHeight', 'get').mockReturnValue(height)
  vi.spyOn(HTMLElement.prototype, 'offsetTop', 'get').mockImplementation(function (this: HTMLElement) {
    return fake.rows().findIndex(({ key }) => key === this.dataset.key) * height
  })
  const feed = screen.getByRole('log')
  Object.defineProperties(feed, { clientHeight: { value: 400 }, scrollHeight: { get: () => fake.rows().length * height } })
  const template = fake.rows().find(({ channel }) => channel === 1)!
  await act(async () => fake.feed(
    Array.from({ length: 1000 }, (_, i) => ({ ...template, key: String(1000 + i) })), fake.rows().map(({ key }) => key)))
  const evict = () => act(async () => fake.feed([], [fake.rows()[0].key]))

  await act(async () => fake.set('chat', { jump: '1200' }))
  await act(async () => screen.getByRole('button', { name: 'Jump to mention' }).click())
  expect(feed.querySelector('[data-key="1200"]')).not.toBeNull()
  expect(feed.scrollTop).toBe(200 * height - 190)
  await evict()
  expect(feed.scrollTop).toBe(199 * height - 190)

  feed.scrollTop = 800 * height
  await act(async () => { fireEvent.scroll(feed) })
  await evict()
  expect(feed.scrollTop).toBe(799 * height)
})

test('a new font size keeps the row that the player reads', async () => {
  let height = 20
  layRows(() => height)
  await act(async () => fake.set('chat', { view: { kind: 'combined' } }))
  const feed = screen.getByRole('log')
  Object.defineProperties(feed, { clientHeight: { value: 100 }, scrollHeight: { get: () => 20 * height } })
  const scroll = () => act(async () => { fireEvent.scroll(feed) })
  await scroll()
  feed.scrollTop = 200
  await scroll()
  height = 30
  await scroll()
  expect(feed.scrollTop).toBe(300)
})

test('the composer fits its text again after a change of the font size', async () => {
  Object.defineProperty(composer(), 'scrollHeight', { value: 54 })
  const { appearance } = state.preferences
  await act(async () => fake.set('preferences', { appearance: { ...appearance, fontSize: 22 } }))
  expect(composer().style.height).toBe('54px')
})

test('the keys of the edit history work only in text fields', async () => {
  const command = vi.fn(() => true)
  Object.assign(document, { execCommand: command })
  fireEvent.keyDown(document.body, { key: 'z', ctrlKey: true })
  expect(command).not.toHaveBeenCalled()
  composer().focus()
  fireEvent.keyDown(document.activeElement!, { key: 'z', ctrlKey: true })
  fireEvent.keyDown(document.activeElement!, { key: 'Z', ctrlKey: true, shiftKey: true })
  expect(command.mock.calls).toEqual([['undo'], ['redo']])
  Reflect.deleteProperty(document, 'execCommand')
})

test('a field never brings back the text of another conversation or changes another field', async () => {
  const user = userEvent.setup()
  await user.type(composer(), 'draft')
  const global = composer()
  await act(async () => fake.set('chat', { view: { kind: 'channel', id: 3 } }))
  expect(global.isConnected).toBe(false)
  expect(document.activeElement).toBe(composer('Trade'))
  await act(async () => fake.set('chat', { view: { kind: 'channel', id: 1 } }))
  expect(composer()).toHaveProperty('value', 'draft')

  const undo = () => fireEvent(composer(), new InputEvent('beforeinput', { inputType: 'historyUndo', bubbles: true, cancelable: true }))
  expect(undo()).toBe(true)
  await user.click(screen.getByRole('button', { name: 'Emoji' }))
  expect(document.activeElement).not.toBe(composer())
  expect(undo()).toBe(false)
})

test('Escape closes the open menu before it leaves the composer', async () => {
  const user = userEvent.setup()
  await user.click(screen.getByRole('button', { name: 'Overlay actions' }))
  await user.keyboard('{Escape}')
  expect(screen.queryByRole('menu')).toBeNull()
  expect(calls('surface')).toEqual([])
  await user.click(composer())
  await user.keyboard('{Escape}')
  expect(calls('surface')).toEqual([{ kind: 'returnFocus' }])
})

test('the expiry warning covers only the last five minutes', async () => {
  vi.useFakeTimers()
  try {
    const expiry = Date.now() + 10 * 60_000
    await act(async () => fake.set('account', { expiryMs: String(expiry) }))
    const warning = () => screen.queryByText(/^Your sign-in expires at/)
    expect(warning()).toBeNull()
    await act(async () => { vi.advanceTimersByTime(6 * 60_000) })
    expect(warning()).toBeTruthy()
    await act(async () => { vi.advanceTimersByTime(4 * 60_000) })
    expect(warning()).toBeNull()
  } finally {
    vi.useRealTimers()
  }
})

test('a connection problem stays visible and can be retried', async () => {
  const user = userEvent.setup()
  await act(async () => fake.set('session', { phase: 'stopped', problem: 'transport' }))
  await user.click(screen.getByRole('button', { name: 'Retry' }))
  expect(calls('account')).toEqual([{ kind: 'retry' }])
  await act(async () => fake.set('session', { phase: 'connected', problem: null, moderator: false }))
  expect(screen.queryByRole('button', { name: 'Retry' })).toBeNull()
})

test('the dot tells the connection, and the players show only in a world', async () => {
  const user = userEvent.setup()
  await act(async () => {
    fake.set('session', { phase: 'connected' })
    fake.set('bridge', { status: 'live', count: 2, names: ['Self', 'Peer'], sendable: [] })
    fake.set('chat', { revealed: [7] })
  })
  await user.hover(screen.getByRole('button', { name: 'Connection status: live' }))
  expect(document.querySelector('.server-count')?.textContent).toBe('2 Server')
  expect(screen.getByRole('tooltip').textContent).toContain('2 observed on Server')
  await act(async () => {
    fake.set('session', { phase: 'backoff' })
    fake.set('chat', { revealed: [] })
  })
  expect(screen.getByRole('button', { name: 'Connection status: offline' }).textContent).toBe('')
  expect(document.querySelector('.server-count')).toBeNull()
  expect(screen.getByRole('tooltip').textContent).not.toContain('Server')
})

test('a newer release turns the dot red in turns and is offered as a download', async () => {
  const user = userEvent.setup()
  await act(async () => {
    fake.set('session', { phase: 'connected' })
    fake.set('build', { update: '1.1.0' })
  })
  const dot = screen.getByRole('button', { name: 'Connection status: live, update available' })
  expect(dot.classList.contains('update')).toBe(true)
  await user.hover(dot)
  expect(screen.getByRole('tooltip').textContent).toContain('Update available: v1.1.0')
  await user.click(screen.getByRole('button', { name: 'Overlay actions' }))
  await user.click(screen.getByRole('menuitem', { name: 'Download v1.1.0' }))
  expect(calls('open_link')).toEqual([{ kind: 'app', target: { kind: 'updates' } }])
})

test('the player list stays while the pointer is on it', async () => {
  vi.useFakeTimers()
  try {
    const button = screen.getByRole('button', { name: /^Connection status/ })
    const wait = (ms: number) => act(async () => { vi.advanceTimersByTime(ms) })
    fireEvent.pointerEnter(button)
    act(() => button.focus())
    const popup = screen.getByRole('tooltip')
    fireEvent.pointerOut(button, { relatedTarget: document.body })
    await wait(200)
    fireEvent.pointerOver(popup, { relatedTarget: document.body })
    await wait(1000)
    act(() => button.blur())
    expect(screen.queryByRole('tooltip')).toBe(popup)
    fireEvent.pointerOut(popup, { relatedTarget: document.body })
    await wait(250)
    expect(screen.queryByRole('tooltip')).toBeNull()
  } finally {
    vi.useRealTimers()
  }
})

test('text is copied from the player list and from a selection in the feed', async () => {
  const user = userEvent.setup()
  const write = vi.spyOn(navigator.clipboard, 'writeText').mockResolvedValue()
  await act(async () => {
    fake.set('bridge', { status: 'live', count: 2, names: ['Self', 'Peer'], sendable: [] })
    fake.set('chat', { revealed: [7] })
  })
  await user.hover(screen.getByRole('button', { name: /^Connection status/ }))
  fireEvent.contextMenu(screen.getByText('Peer'))
  await user.click(screen.getByRole('menuitem', { name: 'Copy Peer' }))
  expect(write).toHaveBeenLastCalledWith('Peer')
  expect(screen.getByRole('tooltip')).toBeTruthy()

  const sender = document.querySelector('.sender.name')!
  getSelection()!.selectAllChildren(sender)
  fireEvent.click(sender)
  expect(composer()).toHaveProperty('value', '')
  fireEvent.contextMenu(sender)
  await user.click(screen.getByRole('menuitem', { name: 'Copy' }))
  expect(write).toHaveBeenLastCalledWith(sender.textContent)
  getSelection()!.removeAllRanges()
})

test('the menu refreshes an open connection', async () => {
  const user = userEvent.setup()
  await act(async () => fake.set('session', { phase: 'connected' }))
  await user.click(screen.getByRole('button', { name: 'Overlay actions' }))
  await user.click(screen.getByRole('menuitem', { name: 'Refresh' }))
  expect(calls('account')).toEqual([{ kind: 'retry' }])
})

test('the menu offers Quit beside a tray icon', async () => {
  const user = userEvent.setup()
  await act(async () => fake.set('window', { tray: true }))
  await user.click(screen.getByRole('button', { name: 'Overlay actions' }))
  await user.click(screen.getByRole('menuitem', { name: 'Quit' }))
  expect(calls('surface')).toEqual([{ kind: 'quit' }])
})

test('a change of manual click-through shows a notice', async () => {
  await act(async () => fake.set('window', { pointer: 'manual' }))
  expect(screen.getByText('Click-through on. Press End to turn it off.')).toBeTruthy()
  const label = () => document.querySelector('.click-through')?.textContent
  expect(label()).toBe('Click-through (End)')
  await act(async () => fake.set('window', { pointer: 'normal' }))
  expect(screen.getByText('Click-through off.')).toBeTruthy()
  expect(label()).toBeUndefined()

  const taken = state.preferences.keys.map(key => ({ ...key, status: 'conflicting' as const }))
  await act(async () => fake.set('preferences', { keys: taken }))
  await act(async () => fake.set('window', { pointer: 'manual' }))
  expect(screen.getByText('Click-through on. Turn it off in the tray menu.')).toBeTruthy()
  expect(label()).toBe('Click-through')
})

test('click-through names only a key that works outside the game', async () => {
  const label = () => document.querySelector('.click-through')?.textContent
  await act(async () => fake.set('window', { pointer: 'manual', running: false, tray: true }))
  expect(screen.getByText('Click-through on. Turn it off in the tray menu.')).toBeTruthy()
  expect(label()).toBe('Click-through')
  await act(async () => fake.set('window', { tray: false }))
  expect(label()).toBe('Click-through (Ins)')
})

test('a toast follows the composer when the window changes its size', async () => {
  await act(async () => fake.set('window', { pointer: 'manual' }))
  const toast = screen.getByText(/^Click-through on/)
  vi.spyOn(document.querySelector('.toast-place')!, 'getBoundingClientRect').mockReturnValue(new DOMRect(0, innerHeight - 80, 0, 0))
  act(() => { dispatchEvent(new Event('resize')) })
  expect(toast.style.bottom).toBe('80px')
})

test('evicting rows at the top does not accumulate negative anchor scroll', async () => {
  const height = 20
  let offset = 0
  vi.spyOn(HTMLElement.prototype, 'offsetHeight', 'get').mockImplementation(() => height)
  vi.spyOn(HTMLElement.prototype, 'offsetTop', 'get').mockImplementation(function (this: HTMLElement) {
    return offset + fake.rows().findIndex(({ key }) => key === this.dataset.key) * height
  })
  await act(async () => fake.set('chat', { view: { kind: 'combined' } }))
  const feed = screen.getByRole('log')
  Object.defineProperties(feed, { clientHeight: { value: 100 }, scrollHeight: { get: () => fake.rows().length * height } })
  await act(async () => { fireEvent.scroll(feed) })
  feed.scrollTop = 0
  await act(async () => { fireEvent.scroll(feed) })
  await act(async () => fake.feed([], [fake.rows()[0].key]))
  await act(async () => fake.feed([], [fake.rows()[0].key]))
  offset = 50
  await act(async () => { fireEvent.scroll(feed) })
  expect(feed.scrollTop).toBe(50)
})
