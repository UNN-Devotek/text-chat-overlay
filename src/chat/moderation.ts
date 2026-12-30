import { useProjection } from '../ipc/store'
import type { MenuItem } from '../shell/Popup'
import { fillComposer } from './compose'
import { useDrafts } from './drafts'
import { useView } from './useNavigation'

const ACTIONS = [
  ['Mute…', '/mute'], ['Unmute…', '/unmute'], ['Ban…', '/ban'], ['Unban…', '/unban'],
  ['Add note…', '/note'], ['Send mod notice…', '/send-mod-notice'], ['Bonk…', '/bonk'],
] as const

/** In lower case, for a comparison that ignores case. */
export const useOwnName = () => useProjection(({ state }) => state.account.name?.toLowerCase())

/** Menu entries that write a moderator command into the composer. Nothing is sent before the moderator confirms it. */
export function useModeratorItems(name: string | null): MenuItem[] {
  const drafts = useDrafts()
  const view = useView()
  // The inbox has no composer for the command.
  const moderator = useProjection(({ state }) => state.session.moderator) && view.kind !== 'inbox'
  const ownName = useOwnName()
  // A quotation mark would end the quoted argument, so the command could reach another player.
  if (!moderator || !name || name.includes('"') || name.toLowerCase() === ownName) return []
  const argument = /\s/.test(name) ? `"${name}"` : name
  return ACTIONS.map(([label, command]) => ({
    label,
    run() {
      drafts.setAside(view)
      fillComposer(`${command} ${argument} `)
    },
  }))
}
