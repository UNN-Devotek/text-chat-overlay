import { readable, usePalette } from '../chat/contrast'
import { tint } from '../chat/FeedRow'
import { useProjection } from '../ipc/store'

/** The color that the relay gives the tag in chat. */
const COLOR = '#2973d4'

export function ModeratorTag() {
  const moderator = useProjection(({ state }) => state.session.moderator)
  const palette = usePalette()
  return moderator && <> <span className="tag tint" style={tint(readable(COLOR, palette))}>[MOD]</span></>
}
