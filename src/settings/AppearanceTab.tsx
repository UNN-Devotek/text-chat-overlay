import { Channels, Colors, OpacityAndScale, ThemeAndFont, WindowSize } from './AppearanceSections'
import type { Edits } from './edits'
import type { OnError } from './faults'

export function AppearanceTab({ edits, onError }: { edits: Edits, onError: OnError }) {
  return (
    <div className="tco-section">
      <WindowSize />
      <ThemeAndFont edits={edits} />
      <Colors edits={edits} />
      <OpacityAndScale edits={edits} />
      <Channels edits={edits} onError={onError} />
    </div>
  )
}
