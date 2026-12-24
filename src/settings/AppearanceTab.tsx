import { useEffect, useId, useState } from 'react'
import { useProjection, useStore } from '../ipc/store'
import { usePalette } from '../chat/contrast'
import { FONT_OPTIONS, FONT_SAMPLE, THEMES } from '../styles/themes'
import { ChannelLayout } from './ChannelLayout'
import { SelectPopover, Slider, Toggle } from './controls'
import type { Edits, SliderKind } from './edits'
import { formatFault, type OnError } from './faults'

export function AppearanceTab({ edits: { drafts, send, flush, input }, onError }: { edits: Edits, onError: OnError }) {
  const store = useStore()
  const appearance = useProjection(({ state }) => state.preferences.appearance)
  const fadeWhenIdle = useProjection(({ state }) => state.preferences.fadeWhenIdle)
  const autoHideMode = useProjection(({ state }) => state.preferences.autoHideMode)
  const idleCollapseSeconds = useProjection(({ state }) => state.preferences.idleCollapseSeconds)
  const layout = useProjection(({ state }) => state.preferences.layout)
  const bounds = useProjection(({ state }) => state.window.bounds)
  const { accent } = usePalette()

  const [widthText, setWidthText] = useState(String(bounds.width))
  const [heightText, setHeightText] = useState(String(bounds.height))
  const [sizeStatus, setSizeStatus] = useState<string | null>(null)
  const [sizeBusy, setSizeBusy] = useState(false)

  const widthId = useId()
  const heightId = useId()

  useEffect(() => {
    setWidthText(String(bounds.width))
    setHeightText(String(bounds.height))
  }, [bounds.width, bounds.height])

  async function applySize() {
    const width = Number(widthText)
    const height = Number(heightText)
    if (!Number.isSafeInteger(width) || !Number.isSafeInteger(height) || width <= 0 || height <= 0) {
      setSizeStatus('Enter positive whole-pixel dimensions.')
      return
    }
    setSizeBusy(true)
    setSizeStatus('Applying size…')
    try {
      const actual = await store.call('surface', { kind: 'size', width, height })
      if (actual) {
        setWidthText(String(actual.width))
        setHeightText(String(actual.height))
        setSizeStatus(`Applied ${actual.width}×${actual.height}`)
      } else {
        setSizeStatus('Could not resize the window.')
      }
    } catch (err) {
      setSizeStatus(formatFault(err))
    } finally {
      setSizeBusy(false)
    }
  }

  async function resetLayout() {
    onError(null)
    try {
      await store.call('preferences', { kind: 'resetLayout' })
    } catch (err) {
      onError(formatFault(err))
    }
  }

  const slider = (kind: SliderKind, accepted: number) => ({
    value: drafts[kind] ?? accepted,
    onInput: (value: number) => input(kind, value),
    onCommit: () => void flush(),
  })

  return (
    <div className="tco-section">
      <h3 className="tco-sec">Window size</h3>
      <div className="tco-row tco-line">
        <label className="tco-lbl" htmlFor={widthId}>
          Width (px)
          <input
            id={widthId}
            type="number"
            min={1}
            step={1}
            className="tco-input tco-input-num"
            aria-label="Overlay width in pixels"
            value={widthText}
            onChange={e => setWidthText(e.target.value)}
          />
        </label>
        <label className="tco-lbl" htmlFor={heightId}>
          Height (px)
          <input
            id={heightId}
            type="number"
            min={1}
            step={1}
            className="tco-input tco-input-num"
            aria-label="Overlay height in pixels"
            value={heightText}
            onChange={e => setHeightText(e.target.value)}
          />
        </label>
        <button type="button" className="tco-btn" disabled={sizeBusy} onClick={() => void applySize()}>
          Apply size
        </button>
      </div>
      {sizeStatus && <div className="tco-note" role="status">{sizeStatus}</div>}
      <p className="tco-note">
        Dimensions use desktop logical pixels and clamp to the monitor work area (minimum 320×280).
      </p>

      <h3 className="tco-sec">Live status</h3>
      <Toggle
        label="Always show observed server players"
        checked={layout?.alwaysShowServerStats ?? true}
        disabled={layout === null}
        onChange={value => send({ kind: 'alwaysShowServerStats', value })}
      />

      <h3 className="tco-sec">Theme and font</h3>
      <SelectPopover
        label="Theme"
        ariaLabel="Theme"
        value={appearance.themeId}
        options={THEMES}
        onChange={value => send({ kind: 'themeId', value })}
      />
      <SelectPopover
        label="Font"
        ariaLabel="Chat font"
        value={appearance.fontId}
        options={FONT_OPTIONS}
        onChange={value => send({ kind: 'fontId', value })}
      />
      <div
        className="tco-font-preview"
        data-font-id={appearance.fontId}
        aria-label="Font preview"
      >
        {FONT_SAMPLE}
      </div>
      <div className="tco-row">
        <span className="tco-lbl">Mention color</span>
        <div className="tco-inline-actions">
          <input
            type="color"
            className="tco-color-input"
            aria-label="Mention color"
            value={(appearance.mentionColor ?? accent).toLowerCase()}
            onChange={e => send({ kind: 'mentionColor', value: e.target.value.toUpperCase() })}
          />
          {appearance.mentionColor && (
            <button
              type="button"
              className="tco-btn tco-btn-sm"
              aria-label="Reset mention color"
              onClick={() => send({ kind: 'mentionColor', value: null })}
            >
              Reset
            </button>
          )}
        </div>
      </div>

      <h3 className="tco-sec">Opacity, scanlines and scale</h3>
      <Slider
        label="Background Opacity"
        min={0}
        max={1}
        step={0.01}
        format={v => `${Math.round(v * 100)}%`}
        {...slider('windowOpacity', appearance.windowOpacity)}
      />
      <Slider
        label="Text Opacity"
        min={0.3}
        max={1}
        step={0.01}
        format={v => `${Math.round(v * 100)}%`}
        {...slider('textOpacity', appearance.textOpacity)}
      />
      <Slider
        label="Scanline Intensity"
        min={0}
        max={1}
        step={0.01}
        format={v => `${Math.round(v * 100)}%`}
        {...slider('scanlineIntensity', appearance.scanlineIntensity)}
      />
      <Slider
        label="Scale (font size)"
        min={9}
        max={22}
        step={1}
        format={v => `${v}pt`}
        {...slider('fontSize', appearance.fontSize)}
      />
      <Toggle
        label="Show footer hints (keybind bar at the bottom)"
        checked={appearance.showHints}
        onChange={value => send({ kind: 'showHints', value })}
      />
      <Toggle
        label="Show unread channel dots"
        checked={appearance.showUnreadDots}
        onChange={value => send({ kind: 'showUnreadDots', value })}
      />

      <h3 className="tco-sec">Idle behavior</h3>
      <Toggle
        label="Auto-hide chat when idle"
        checked={fadeWhenIdle}
        onChange={value => send({ kind: 'fadeWhenIdle', value })}
      />
      <div className="tco-row">
        <span className="tco-lbl">Auto-hide mode</span>
        <div className="tco-inline-actions" role="group" aria-label="Auto-hide mode">
          <button
            type="button"
            className={autoHideMode === 'subtabs' ? 'tco-btn tco-btn-active' : 'tco-btn'}
            aria-pressed={autoHideMode === 'subtabs'}
            onClick={() => send({ kind: 'autoHideMode', value: 'subtabs' })}
          >
            SUB-TABS COLLAPSE
          </button>
          <button
            type="button"
            className={autoHideMode === 'full' ? 'tco-btn tco-btn-active' : 'tco-btn'}
            aria-pressed={autoHideMode === 'full'}
            onClick={() => send({ kind: 'autoHideMode', value: 'full' })}
          >
            FULL AUTO-HIDE
          </button>
        </div>
      </div>
      <Slider
        label="Auto-hide delay"
        min={5}
        max={120}
        step={1}
        format={v => `${v}s`}
        {...slider('idleCollapseSeconds', idleCollapseSeconds)}
      />

      <h3 className="tco-sec">Timestamps</h3>
      <Toggle
        label="Show message timestamps"
        checked={appearance.showTimestamps}
        onChange={value => send({ kind: 'showTimestamps', value })}
      />
      {appearance.showTimestamps && (
        <div className="tco-row">
          <span className="tco-lbl">Time format</span>
          <div className="tco-inline-actions" role="group" aria-label="Time format">
            <button
              type="button"
              className={appearance.timestampFormat === '12h' ? 'tco-btn tco-btn-active' : 'tco-btn'}
              aria-pressed={appearance.timestampFormat === '12h'}
              onClick={() => send({ kind: 'timestampFormat', value: '12h' })}
            >
              12-hour
            </button>
            <button
              type="button"
              className={appearance.timestampFormat === '24h' ? 'tco-btn tco-btn-active' : 'tco-btn'}
              aria-pressed={appearance.timestampFormat === '24h'}
              onClick={() => send({ kind: 'timestampFormat', value: '24h' })}
            >
              24-hour
            </button>
          </div>
        </div>
      )}

      <h3 className="tco-sec">Channel layout and colors</h3>
      {layout === null ? (
        <p className="tco-note">Sign in to customize channel order, visibility and colors.</p>
      ) : (
        <>
          <ChannelLayout layout={layout} onEdit={value => send({ kind: 'layout', value })} />
          <div className="tco-row">
            <button type="button" className="tco-btn" onClick={() => void resetLayout()}>
              Reset layout
            </button>
          </div>
        </>
      )}
    </div>
  )
}
