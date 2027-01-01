import { useId, useState } from 'react'
import { MESSAGE_SOUNDS, NOTIFICATION_SOUNDS, playSound } from '../chat/sound'
import { useProjection } from '../ipc/store'
import { AccountSection } from './AccountSection'
import { IdleBehavior, LiveStatus, Timestamps } from './AppearanceSections'
import { BridgeModeSection } from './BridgeModeSection'
import { ChipInput, SelectPopover, Slider, Toggle, percent } from './controls'
import type { Edits } from './edits'
import type { OnError } from './faults'
import { ModeratorSection } from './ModeratorSection'
import { useRun } from './run'

type Props = { edits: Edits, onError: OnError }

export function GeneralTab({ edits, onError }: Props) {
  return (
    <div className="tco-section">
      <AccountSection showFolder onError={onError} />
      <StartWithSystem onError={onError} />
      <ClickThrough onError={onError} />
      <ModeratorSection edits={edits} />
      <BridgeModeSection onError={onError} />
      <LiveStatus edits={edits} />
      <Notifications edits={edits} />
      <IgnoredPlayers onError={onError} />
      <IdleBehavior edits={edits} />
      <Timestamps edits={edits} />
    </div>
  )
}

function StartWithSystem({ onError }: Pick<Props, 'onError'>) {
  const run = useRun(onError)
  const isWindows = useProjection(({ state }) => state.build.platform === 'windows')
  const enabled = useProjection(({ state }) => state.window.startWithSystem)
  if (enabled === null) return null

  return (
    <div className="tco-section">
      <h3 className="tco-sec">Startup</h3>
      <Toggle
        label={isWindows ? 'Start with Windows' : 'Start with Linux'}
        checked={enabled}
        onChange={value => void run('surface', { kind: 'startWithSystem', enabled: value })}
      />
      <p className="tco-note">The overlay waits in the tray and shows itself when Fallout 76 runs.</p>
    </div>
  )
}

function ClickThrough({ onError }: Pick<Props, 'onError'>) {
  const run = useRun(onError)
  const enabled = useProjection(({ state }) => state.window.pointer === 'manual')

  return (
    <div className="tco-section">
      <h3 className="tco-sec">Mouse</h3>
      <Toggle
        label="Click-through (always)"
        checked={enabled}
        onChange={value => void run('surface', { kind: 'clickThrough', enabled: value })}
      />
      <p className="tco-note">Clicks on the chat go to the game. It is off again after a restart of the overlay.</p>
    </div>
  )
}

function Notifications({ edits: { send, slider } }: Pick<Props, 'edits'>) {
  const notifications = useProjection(({ state }) => state.preferences.notifications)
  const messageVolume = slider('messageVolume')
  const notificationVolume = slider('notificationVolume')

  return (
    <>
      <h3 className="tco-sec">Notifications</h3>
      <ChipInput
        label="Notify keywords"
        placeholder="Add a word to watch for…"
        values={notifications.notifyKeywords}
        minLength={2}
        onChange={value => send({ kind: 'notifyKeywords', value })}
      />
      <p className="tco-note">
        Press Enter or Tab to add a keyword. Matches word-start prefixes case-insensitively in decoded message text.
      </p>
      <SelectPopover
        label="New message sound"
        ariaLabel="New message sound"
        value={notifications.messageSound}
        options={MESSAGE_SOUNDS}
        onPreview={sound => playSound(sound, messageVolume.value)}
        onChange={value => send({ kind: 'messageSound', value })}
      />
      <Slider label="New message volume" min={0} max={1} step={0.01} format={percent} {...messageVolume} />
      <SelectPopover
        label="Notification sound"
        ariaLabel="Notification sound"
        value={notifications.notificationSound}
        options={NOTIFICATION_SOUNDS}
        onPreview={sound => playSound(sound, notificationVolume.value)}
        onChange={value => send({ kind: 'notificationSound', value })}
      />
      <Slider label="Notification volume" min={0} max={1} step={0.01} format={percent} {...notificationVolume} />
      <p className="tco-note">
        A notification is a mention, a keyword or a private message. Other new messages play the first sound.
      </p>
    </>
  )
}

function IgnoredPlayers({ onError }: Pick<Props, 'onError'>) {
  const run = useRun(onError)
  const layout = useProjection(({ state }) => state.preferences.layout)
  const [ignoreDraft, setIgnoreDraft] = useState('')
  const ignoreInputId = useId()

  async function addIgnore() {
    const sender = ignoreDraft.trim()
    if (sender && await run('navigate', { kind: 'ignore', sender })) setIgnoreDraft('')
  }

  return (
    <>
      <h3 className="tco-sec">Ignored players</h3>
      {layout === null ? (
        <p className="tco-note">Sign in to manage ignored players.</p>
      ) : (
        <>
          <div className="tco-row">
            <label className="tco-lbl" htmlFor={ignoreInputId}>Ignore sender by exact name</label>
            <div className="tco-line">
              <input
                id={ignoreInputId}
                type="text"
                className="tco-input"
                value={ignoreDraft}
                placeholder="Exact player name…"
                onChange={e => setIgnoreDraft(e.target.value)}
                onKeyDown={e => {
                  if (e.nativeEvent.isComposing || e.keyCode === 229) return
                  if (e.key === 'Enter') {
                    e.preventDefault()
                    void addIgnore()
                  }
                }}
              />
              <button
                type="button"
                className="tco-btn"
                disabled={!ignoreDraft.trim()}
                onClick={() => void addIgnore()}
              >
                Ignore
              </button>
            </div>
          </div>
          {layout.ignoredSenders.length > 0 && (
            <div className="tco-chips" aria-label="Ignored players list">
              {layout.ignoredSenders.map(sender => (
                <span key={sender} className="tco-chip">
                  <span>{sender}</span>
                  <button
                    type="button"
                    className="tco-chip-x"
                    aria-label={`Unignore ${sender}`}
                    onClick={() => void run('navigate', { kind: 'unignore', sender })}
                  >
                    ×
                  </button>
                </span>
              ))}
            </div>
          )}
          <p className="tco-note">
            Matches exact trimmed sender names locally. A player who renames bypasses this filter, and namesakes can be hidden.
          </p>
        </>
      )}
    </>
  )
}
