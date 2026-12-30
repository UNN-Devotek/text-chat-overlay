import {
  Channels, Colors, IdleBehavior, LiveStatus, OpacityAndScale, ThemeAndFont, Timestamps, WindowSize,
} from './AppearanceSections'
import type { Edits } from './edits'
import type { OnError } from './faults'

export function AppearanceTab({ edits, onError }: { edits: Edits, onError: OnError }) {
  return (
    <div className="tco-section">
      <WindowSize />
      <LiveStatus edits={edits} />
      <ThemeAndFont edits={edits} />
      <Colors edits={edits} />
      <OpacityAndScale edits={edits} />
      <Timestamps edits={edits} />
      <IdleBehavior edits={edits} />
      <Channels edits={edits} onError={onError} />
    </div>
  )
}
