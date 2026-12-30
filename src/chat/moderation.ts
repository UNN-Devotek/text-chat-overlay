import { useProjection } from '../ipc/store'
import type { MenuItem } from '../shell/Popup'
import { fillComposer } from './compose'

const ACTIONS = [
  ['Mute…', '/mute'], ['Unmute…', '/unmute'], ['Ban…', '/ban'], ['Unban…', '/unban'],
  ['Add note…', '/note'], ['Send mod notice…', '/send-mod-notice'], ['Bonk…', '/bonk'],
] as const

/** Menu entries that write a moderator command into the composer. Nothing is sent before the moderator confirms it. */
export function useModeratorItems(name: string | null): MenuItem[] {
  const moderator = useProjection(({ state }) => state.session.moderator)
  // A quotation mark would end the quoted argument, so the command could reach another player.
  if (!moderator || !name || name.includes('"')) return []
  const argument = /\s/.test(name) ? `"${name}"` : name
  return ACTIONS.map(([label, command]) => ({ label, run: () => fillComposer(`${command} ${argument} `) }))
}
