import { expect, test } from 'vitest'
import { rows, state } from '../ipc/fixtures'
import type { Row } from '../ipc/types'
import { EMPTY_LAYOUT, blockedReason, hideTab, moveTab, rowsOf, visibleTabs } from './channels'
import { readable } from './contrast'
import { emojisIn } from './emoji'
import { createHeights, mountedRange, shiftedStart } from './feedWindow'
import { suggest } from './suggestions'
import { isOwnWhisper, searchThreads, threads } from './whispers'

const row = (key: number, change: Partial<Row> = {}): Row => ({
  ...rows[0], key: String(key), channel: 1, sender: 'Player B', peer: null,
  spans: [{ kind: 'text', value: `text ${key}` }], ...change,
})

test('moving a tab keeps the saved place of a channel that has no tab', () => {
  const layout = { ...EMPTY_LAYOUT, orders: { game: [1, 7, 3, 6] } }
  const moved = moveTab(layout, [], 6, 1)
  expect(moved.orders.game).toEqual([6, 1, 7, 3])
  expect(visibleTabs(moved, [])).toEqual([6, 1, 3])
  expect(visibleTabs(moved, [7])).toEqual([6, 1, 7, 3])
})

test('hiding the default channel chooses the next one and removes its rows from the combined feed', () => {
  const layout = hideTab({ ...EMPTY_LAYOUT, defaultKey: 1 }, [], 1)
  expect(layout).toMatchObject({ hidden: [1], defaultKey: 3 })
  const all = [row(1), row(2, { channel: 3 }), row(3, { channel: 7 }), row(4, { channel: 5 })]
  expect(rowsOf(all, { kind: 'combined' }, layout, []).map(({ key }) => key)).toEqual(['2', '4'])
  expect(rowsOf(all, { kind: 'channel', id: 1 }, hideTab(layout, [], 5), []).map(({ key }) => key)).toEqual(['1', '2'])
})

test('a bridge channel names the first thing that stops sending', () => {
  const live = {
    build: state.build,
    window: { ...state.window, running: true },
    bridge: { ...state.bridge, status: 'live' as const, sendable: [] },
    session: { ...state.session, phase: 'connected' as const },
  }
  expect(blockedReason(1, { ...live, window: { ...live.window, running: false } })).toBeNull()
  expect(blockedReason(7, { ...live, build: { ...live.build, gameChannels: false } })).toContain('does not accept')
  expect(blockedReason(7, { ...live, window: { ...live.window, running: false } })).toContain('Start Fallout 76')
  expect(blockedReason(7, { ...live, bridge: { ...live.bridge, status: 'waiting' } })).toContain('Install')
  expect(blockedReason(7, { ...live, bridge: { ...live.bridge, status: 'expired' } })).toContain('Enter a world')
  expect(blockedReason(7, { ...live, bridge: { ...live.bridge, status: 'conflicting' } })).toContain('one script extender')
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

test('an unreadable color falls back to a readable one', () => {
  const palette = { accent: '#c8a840', text: '#f0e6c8', background: '10 12 8' }
  expect(readable('#4A9FE0', palette)).toBe('rgb(74 159 224)')
  expect(readable('#202020', palette)).toBe('rgb(240 230 200)')
  expect(readable('#202020', { ...palette, text: '#111111' })).toBe('white')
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
  const all = [row(1, { sender: 'Vault Trader' }), row(2, { sender: 'Vaultless', channel: 8, peer: 'Vaultless' })]
  expect(suggest('/w', 2, all)).toMatchObject({ start: 0, end: 2 })
  expect(suggest('say /w', 6, all)).toBeNull()
  expect(suggest('hi @va there', 6, all)).toMatchObject({ start: 3, end: 6, choices: [{ value: '@Vault Trader' }] })
  expect(suggest('mail@va', 7, all)).toBeNull()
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
