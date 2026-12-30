import { expect, test } from 'vitest'
import { rows, state } from '../ipc/fixtures'
import type { Row, View } from '../../../src/ipc/types'
import { EMPTY_LAYOUT, blockedReason, hideTab, moveTab, rowsOf, visibleTabs } from '../../../src/chat/channels'
import { overflowing } from '../../../src/chat/useOverflow'
import { mixed, readable, toHex } from '../../../src/chat/contrast'
import { emojisIn } from '../../../src/chat/emoji'
import { createHeights, mountedRange, shiftedStart } from '../../../src/chat/feedWindow'
import { suggest } from '../../../src/chat/suggestions'
import { isOwnWhisper, searchThreads, threads } from '../../../src/chat/whispers'

const row = (key: number, change: Partial<Row> = {}): Row => ({
  ...rows[0], key: String(key), channel: 1, sender: 'Player B', peer: null,
  spans: [{ kind: 'text', value: `text ${key}` }], ...change,
})

test('moving a tab keeps the saved place of a channel that has no tab', () => {
  expect(visibleTabs(EMPTY_LAYOUT, [])).toEqual([1, 6, 3, 5])
  const moved = moveTab({ ...EMPTY_LAYOUT, order: [1, 0, 3, 6] }, 6, 1)
  expect(moved.order).toEqual([6, 1, 0, 3, 7, 4, 5])
  expect(visibleTabs(moved, [])).toEqual([6, 1, 3, 5])
  expect(visibleTabs(moved, [0, 7])).toEqual([6, 1, 0, 3, 7, 5])
})

test('hiding the default channel opens all channels and removes its rows from them', () => {
  const layout = hideTab({ ...EMPTY_LAYOUT, defaultKey: 1 }, 1)
  expect(layout).toMatchObject({ hidden: [1], defaultKey: null })
  const all = [row(1), row(2, { channel: 3 }), row(3, { channel: 4 }), row(4, { channel: 2 })]
  const keys = (view: View) => rowsOf(all, view, layout, []).map(({ key }) => key)
  expect(keys({ kind: 'combined' })).toEqual(['2', '4'])
  expect(keys({ kind: 'channel', id: 3 })).toEqual(['2', '4'])
})

test('tabs that do not fit leave from the end, and the active one stays', () => {
  const widths = [40, 60, 60, 50]
  expect(overflowing(widths, 0, 210, 20)).toEqual([])
  expect(overflowing(widths, 0, 209, 20)).toEqual([3])
  expect(overflowing(widths, 3, 209, 20)).toEqual([2])
  expect(overflowing(widths, 2, 100, 20)).toEqual([0, 1, 3])
})

test('a bridge channel names the first thing that stops sending', () => {
  const live = {
    window: { ...state.window, running: true },
    bridge: { ...state.bridge, status: 'live' as const, sendable: [] },
    session: { ...state.session, phase: 'connected' as const },
  }
  expect(blockedReason(1, { ...live, window: { ...live.window, running: false } })).toBeNull()
  expect(blockedReason(7, { ...live, window: { ...live.window, running: false } })).toContain('Start Fallout 76')
  expect(blockedReason(7, { ...live, bridge: { ...live.bridge, status: 'waiting' } })).toContain('Turn on bridge mode')
  expect(blockedReason(7, { ...live, bridge: { ...live.bridge, status: 'expired' } })).toContain('Enter a world')
  expect(blockedReason(7, { ...live, session: { ...live.session, phase: 'backoff' } })).toContain('Not connected')
  expect(blockedReason(7, live)).toContain('No other player')
  expect(blockedReason(7, { ...live, bridge: { ...live.bridge, sendable: [7] } })).toBeNull()
})

test('the combined feed drops played back server chat that is older than the other channels', () => {
  const server = { channel: 7, playback: true }
  const all = [row(1, { ...server, timestamp: '9' }), row(2, { channel: 7, playback: false, timestamp: '9' }),
    row(3, { timestamp: '10' }), row(4, { ...server, timestamp: '10' })]
  const keys = (rows: Row[]) => rowsOf(rows, { kind: 'combined' }, EMPTY_LAYOUT, [7]).map(({ key }) => key)
  expect(keys(all)).toEqual(['2', '3', '4'])
  expect(keys(all.slice(0, 2))).toEqual(['1', '2'])
})

test('an unreadable color keeps its hue and turns lighter or darker', () => {
  const palette = { accent: '#c8a840', background: '10 12 8' }
  expect([-1, 0, 0.25, 0.5, 1, 2].map(place => mixed(['#000000', '#FF0000', '#FFFFFF'], place))).toEqual(
    ['rgb(0 0 0)', 'rgb(0 0 0)', 'rgb(128 0 0)', 'rgb(255 0 0)', 'rgb(255 255 255)', 'rgb(255 255 255)'])
  expect(mixed(['#4A9FE0'], 0.7)).toBe('rgb(74 159 224)')
  expect(readable('#4A9FE0', palette)).toBe('rgb(74 159 224)')
  expect(readable(null, palette)).toBe('rgb(200 168 64)')
  expect(readable('#2973d4', palette)).toBe('rgb(52 122 214)')
  expect(readable('#000000', palette)).toBe('rgb(128 128 128)')
  expect(readable('#ffffff', { ...palette, background: '255 255 255' })).toBe('rgb(115 115 115)')
})

test('the mounted window never exceeds 300 rows and always covers the viewport', () => {
  const all = Array.from({ length: 1000 }, (_, index) => row(index + 1))
  const heights = createHeights()
  all.forEach(({ key }) => heights.set(key, 20))
  expect(mountedRange(all, null)).toEqual([900, 1000])
  expect(mountedRange(all, '901')).toEqual([900, 1000])
  for (const top of [0, 5000, 19_600]) {
    const start = shiftedStart(all, [900, 1000], heights, top, top + 400) ?? 900
    const [first, end] = mountedRange(all, all[start].key)
    expect(end - first).toBeLessThanOrEqual(300)
    expect(first * 20).toBeLessThanOrEqual(top)
    expect(end * 20).toBeGreaterThanOrEqual(top + 400)
  }
})

test('suggestions complete a command at the start and a public name at the caret', () => {
  const rows = [row(1, { sender: 'Vault Trader' }), row(2, { sender: 'Vaultless', channel: 8, peer: 'Vaultless' })]
  const all = { rows, state }
  expect(suggest('/w', 2, all)).toMatchObject({ start: 0, end: 2 })
  expect(suggest('say /w', 6, all)).toBeNull()
  expect(suggest('hi @va there', 6, all)).toMatchObject({ start: 3, end: 6, choices: [{ value: '@Vault Trader' }] })
  expect(suggest('mail@va', 7, all)).toBeNull()
})

test('only a moderator sees the commands of moderators', () => {
  const found = (text: string, moderator: boolean) =>
    suggest(text, text.length, { rows: [], state: { ...state, session: { ...state.session, moderator } } })
      ?.choices.map(({ value }) => value)
  expect(found('/mut', false)).toBeUndefined()
  expect(found('/mut', true)).toEqual(['/mute'])
  expect(found('/style set-c', false)).toEqual(['/style set-color'])
  expect(found('/online', false)).toEqual(['/online'])
})

test('whispers form one thread per name, and a search reads every message', () => {
  const whisper = (key: number, peer: string, sender = peer) => row(key, { channel: 8, peer, sender })
  const all = [whisper(1, 'Player B'), whisper(2, 'Player C'), whisper(3, 'Player B', 'Player A')]
  const found = threads(all, ['1', '2'])
  expect(found.map(({ peer, unread, preview }) => [peer, unread, preview])).toEqual([
    ['Player B', 1, 'to Player B: text 3'], ['Player C', 1, 'Player C: text 2'],
  ])
  expect(searchThreads(found, all, 'TEXT 1').map(({ peer }) => peer)).toEqual(['Player B'])
})

test('a sent message gives its emoji once and in order', () => {
  expect(emojisIn('go \u{1F600} now \u{1F44D}\u{1F600} 100')).toEqual(['\u{1F600}', '\u{1F44D}'])
})

test('a peer with directional controls is not mistaken for the player', () => {
  expect(isOwnWhisper(row(1, { channel: 8, sender: 'Peer', peer: '\u202ePeer' }))).toBe(false)
  expect(isOwnWhisper(row(2, { channel: 8, sender: 'Me', peer: 'Peer' }))).toBe(true)
})

test('a shortened theme color keeps its color', () => {
  expect(toHex('#fff')).toBe('#ffffff')
  expect(toHex('#1a2b3c')).toBe('#1a2b3c')
})
