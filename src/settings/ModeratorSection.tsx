import { useProjection } from '../ipc/store'
import { Toggle } from './controls'
import type { Edits } from './edits'

export function ModeratorSection({ edits: { send } }: { edits: Edits }) {
  const moderator = useProjection(({ state }) => state.session.moderator)
  const layout = useProjection(({ state }) => state.preferences.layout)
  if (!moderator || !layout) return null

  return (
    <div className="tco-section">
      <h3 className="tco-sec">Moderator</h3>
      <Toggle
        label="Stay open without the game"
        checked={layout.stayOpen}
        onChange={value => send({ kind: 'stayOpen', value })}
      />
      <p className="tco-note">
        The overlay stays open and connected after Fallout 76 closes. If this is off, it closes with the game.
      </p>
    </div>
  )
}
