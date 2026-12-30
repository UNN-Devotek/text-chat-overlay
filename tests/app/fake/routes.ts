import type { Draft, Route, View } from '../../../src/ipc/types'
import catalog from '../../../src/shared/commands.json'

const LIMITS: Record<number, number> = { 0: 500, 1: 300, 3: 300, 4: 500, 5: 1000, 6: 300, 7: 500, 8: 1000 }

function plain(view: View): Route {
  if (view.kind === 'whisper') return { kind: 'message', channel: 8, peer: view.peer }
  if (view.kind === 'inbox') return { kind: 'unavailable', reason: 'readOnly' }
  return { kind: 'message', channel: view.kind === 'channel' ? view.id : 1, peer: null }
}

function resolve(view: View, text: string): { route: Route, body: string } {
  const [first] = text.trim().split(/\s/)
  const command = catalog.commands.find(({ names }) => names.includes(first.toLowerCase()))
  const body = text.trim().slice(first.length).trim()
  const event = (catalog.events as Record<string, string>)[first.toLowerCase()]
  if (event) return { route: { kind: 'message', channel: 6, peer: null }, body: `${event} event on this server.` }
  if (!command || (command.kind === 'help' && body)) {
    const route = plain(view)
    return { route: first.startsWith('/') && route.kind === 'message' ? { ...route, kind: 'command' } : route, body: text }
  }
  if (command.kind === 'help' || command.kind === 'keybinds' || command.kind === 'hide') {
    return { route: { kind: command.kind }, body }
  }
  if (command.kind === 'lookup') return { route: { kind: 'lookup', target: { kind: 'camp' } }, body }
  if (command.kind === 'whisper') {
    const match = /^(?:"([^"]+)"|(\S+))\s+(.+)$/s.exec(body)
    if (match) return { route: { kind: 'message', channel: 8, peer: match[1] ?? match[2] }, body: match[3] }
  }
  if (!body || command.kind !== 'channel') return { route: { kind: 'unavailable', reason: 'usage' }, body }
  return { route: { kind: 'message', channel: command.channel!, peer: null }, body }
}

export function draftOf(view: View, text: string): Draft & { body: string } {
  const { route, body } = resolve(view, text)
  const channel = 'channel' in route ? route.channel : null
  return { view, text, route, body, used: [...body].length, limit: channel === null ? null : LIMITS[channel] }
}
