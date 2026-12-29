import type { Layout, LayoutEdit, Row, State, View } from '../ipc/types'

export const NAMES: Record<number, string> = {
  0: 'Local', 1: 'Global', 2: 'Alert', 3: 'Trade', 4: 'Party', 5: 'Clan', 6: 'Event', 7: 'Server', 8: 'PM',
}
export const PM = 8
export const GLOBAL = 1
export const ALERT = 2
const CLAN = 5
const SERVER = 7
/** The relay needs the players from the bridge file for these channels. */
const BRIDGED = [0, 4, SERVER]
/** These channels have a tab only after Rust has revealed them. */
const REVEALED = [0, 4]
const DEFAULT_ORDER = [GLOBAL, SERVER, 6, 3, ...REVEALED, CLAN]
const COLORS: Record<number, string> = { 1: '#C8A840', 3: '#4A9FE0', 6: '#50C878' }

export const EMPTY_LAYOUT: LayoutEdit = { order: [], hidden: [], defaultKey: null, colors: {} }
export const editable = ({ order, hidden, defaultKey, colors }: LayoutEdit): LayoutEdit =>
  ({ order, hidden, defaultKey, colors })

/** Until Rust has resolved the route of a draft. */
export const limitOf = (id: number) => BRIDGED.includes(id) ? 500 : id === CLAN || id === PM ? 1000 : 300

/** The feed of all channels. Its messages go to Global. */
export const ALL: View = { kind: 'combined' }
export const INBOX: View = { kind: 'inbox' }
export const channelView = (id: number) => ({ kind: 'channel', id }) as View

export const orderOf = ({ order }: LayoutEdit): number[] =>
  [...order, ...DEFAULT_ORDER.filter(id => !order.includes(id))]

export const visibleTabs = (layout: LayoutEdit, revealed: number[]) =>
  orderOf(layout).filter(id => !layout.hidden.includes(id) && (!REVEALED.includes(id) || revealed.includes(id)))

/** The source takes the place of the target. */
export function moveTab(layout: LayoutEdit, source: number, target: number): LayoutEdit {
  const order = orderOf(layout)
  const to = order.indexOf(target)
  order.splice(order.indexOf(source), 1)
  order.splice(to, 0, source)
  return { ...layout, order }
}

export const hideTab = (layout: LayoutEdit, id: number): LayoutEdit => ({
  ...layout, hidden: [...layout.hidden, id], defaultKey: layout.defaultKey === id ? null : layout.defaultKey,
})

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
  if (view.kind === 'whisper') return rows.filter(row => row.channel === PM && row.peer === view.peer)
  if (view.kind === 'channel') return rows.filter(({ channel }) => channel === view.id || channel === ALERT)
  const shown = [...visibleTabs(layout, revealed), ALERT]
  const feed = rows.filter(row => shown.includes(row.channel))
  // Played back server chat may not reach further back than the other channels.
  const others = feed.filter(row => row.channel !== SERVER)
  if (!others.length) return feed
  const oldest = Math.min(...others.map(row => Number(row.timestamp)))
  return feed.filter(row => row.channel !== SERVER || !row.playback || Number(row.timestamp) >= oldest)
}

/** Why a game channel cannot send, or null when it can. */
export function blockedReason(id: number, state: Pick<State, 'window' | 'bridge' | 'session'>): string | null {
  if (!BRIDGED.includes(id)) return null
  if (!state.window.running) return `Start Fallout 76 to send to ${NAMES[id]}.`
  switch (state.bridge.status) {
    case 'waiting': return `Turn on bridge mode and enter a world to send to ${NAMES[id]}.`
    case 'expired': return `Enter a world to send to ${NAMES[id]}.`
  }
  if (state.session.phase !== 'connected') return `Not connected. Sending to ${NAMES[id]} needs a connection.`
  return state.bridge.sendable.includes(id) ? null : `No other player found in ${NAMES[id]}.`
}

export const layoutOf = (state: State): Layout | LayoutEdit => state.preferences.layout ?? EMPTY_LAYOUT
