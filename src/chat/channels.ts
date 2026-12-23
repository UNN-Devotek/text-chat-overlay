import type { Layout, LayoutEdit, Row, State, View } from '../ipc/types'

export const NAMES: Record<number, string> = {
  0: 'Local', 1: 'Global', 2: 'Alert', 3: 'Trade', 4: 'Party', 5: 'Clan', 6: 'Event', 7: 'Server', 8: 'PM',
}
export const CLAN = 5
const GLOBAL = 1
const ALERT = 2
const SERVER = 7
/** The relay needs the server bridge for these channels. */
export const BRIDGED = [0, 4, 7]
const DEFAULT_ORDER = [GLOBAL, 3, 6, ...BRIDGED]
const GROUP = 'game'
const COLORS: Record<number, string> = { 1: '#C8A840', 3: '#4A9FE0', 6: '#50C878' }

export type GameChannel = 0 | 1 | 3 | 4 | 6 | 7
export type MainTab = 'game' | 'clan' | 'pm'

export const EMPTY_LAYOUT: LayoutEdit = { orders: {}, hidden: [], defaultKey: null, colors: {} }
export const editable = ({ orders, hidden, defaultKey, colors }: LayoutEdit): LayoutEdit =>
  ({ orders, hidden, defaultKey, colors })

/** Until Rust has resolved the route of a draft. */
export const limitOf = (id: number) => BRIDGED.includes(id) ? 500 : id === CLAN || id === 8 ? 1000 : 300

export const channelView = (id: number) => ({ kind: 'channel', id }) as View
export const isGlobal = (view: View) => view.kind === 'channel' && view.id === GLOBAL

export function mainTab(view: View): MainTab {
  if (view.kind === 'inbox' || view.kind === 'whisper') return 'pm'
  return view.kind === 'channel' && view.id === CLAN ? 'clan' : 'game'
}

export function availableTabs(layout: LayoutEdit, revealed: number[]): GameChannel[] {
  const available = DEFAULT_ORDER.filter(id => !BRIDGED.includes(id) || revealed.includes(id))
  const saved = (layout.orders[GROUP] ?? []).filter(id => available.includes(id))
  return [...saved, ...available.filter(id => !saved.includes(id))] as GameChannel[]
}

export const visibleTabs = (layout: LayoutEdit, revealed: number[]) =>
  availableTabs(layout, revealed).filter(id => !layout.hidden.includes(id))

export function fallbackView(tabs: number[]): View {
  const id = tabs.includes(GLOBAL) ? GLOBAL : tabs[0]
  return id === undefined ? { kind: 'combined' } : channelView(id)
}

/** The source takes the place of the target. Channels without a tab keep their saved slots. */
export function moveTab(layout: LayoutEdit, revealed: number[], source: number, target: number): LayoutEdit {
  const saved = layout.orders[GROUP] ?? []
  const order = [...saved, ...availableTabs(layout, revealed).filter(id => !saved.includes(id))]
  const from = order.indexOf(source)
  const to = order.indexOf(target)
  if (from < 0 || to < 0 || from === to) return layout
  order.splice(from, 1)
  order.splice(to, 0, source)
  return { ...layout, orders: { ...layout.orders, [GROUP]: order } }
}

export function hideTab(layout: LayoutEdit, revealed: number[], id: number): LayoutEdit {
  const next = { ...layout, hidden: [...new Set([...layout.hidden, id])] }
  if (layout.defaultKey !== id) return next
  const tabs: number[] = visibleTabs(next, revealed)
  return { ...next, defaultKey: tabs.includes(GLOBAL) ? GLOBAL : tabs[0] ?? null }
}

export const showTab = (layout: LayoutEdit, id: number): LayoutEdit =>
  ({ ...layout, hidden: layout.hidden.filter(key => key !== id) })

export const setDefault = (layout: LayoutEdit, id: number | null): LayoutEdit =>
  ({ ...(id === null ? layout : showTab(layout, id)), defaultKey: id })

export function setColor(layout: LayoutEdit, id: number, color: string | null): LayoutEdit {
  const colors = { ...layout.colors }
  delete colors[id]
  return { ...layout, colors: color ? { ...colors, [id]: color } : colors }
}

export const channelColor = (id: number, layout: LayoutEdit): string | null =>
  layout.colors[id] ?? COLORS[id] ?? null

export function rowsOf(rows: Row[], view: View, layout: LayoutEdit, revealed: number[]): Row[] {
  if (view.kind === 'inbox') return []
  if (view.kind === 'whisper') return rows.filter(row => row.channel === 8 && row.peer === view.peer)
  if (view.kind === 'channel' && view.id !== GLOBAL) return rows.filter(row => row.channel === view.id)
  const shown = new Set<number>([...visibleTabs(layout, revealed), ALERT])
  if (!layout.hidden.includes(CLAN)) shown.add(CLAN)
  if (view.kind === 'channel') shown.add(GLOBAL)
  const feed = rows.filter(row => shown.has(row.channel))
  // Played back server chat may not reach further back than the other channels.
  const others = feed.filter(row => row.channel !== SERVER)
  if (!others.length) return feed
  const oldest = Math.min(...others.map(row => Number(row.timestamp)))
  return feed.filter(row => row.channel !== SERVER || !row.playback || Number(row.timestamp) >= oldest)
}

/** Why a game channel cannot send, or null when it can. */
export function blockedReason(id: number, state: Pick<State, 'build' | 'window' | 'bridge' | 'session'>): string | null {
  if (!BRIDGED.includes(id)) return null
  if (!state.build.gameChannels) return `The chat service does not accept messages for ${NAMES[id]} from the overlay yet.`
  if (!state.window.running) return `Start Fallout 76 to send to ${NAMES[id]}.`
  switch (state.bridge.status) {
    case 'waiting': return `Install the server bridge mod to send to ${NAMES[id]}.`
    case 'expired': return `Enter a world to send to ${NAMES[id]}.`
    case 'conflicting': return `Keep only one script extender to send to ${NAMES[id]}.`
  }
  if (state.session.phase !== 'connected') return `Not connected. Sending to ${NAMES[id]} needs a connection.`
  return state.bridge.sendable.includes(id) ? null : `No other player found in ${NAMES[id]}.`
}

export const layoutOf = (state: State): Layout | LayoutEdit => state.preferences.layout ?? EMPTY_LAYOUT
