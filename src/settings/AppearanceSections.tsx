import { useEffect, useId, useState } from 'react'
import { useProjection, useStore } from '../ipc/store'
import { toHex, usePalette } from '../chat/contrast'
import type { ColorPart, Paint } from '../ipc/types'
import { FONT_OPTIONS, THEMES } from '../styles/themes'
import { hasGradient, stopsOf } from '../styles/useAppearance'
import { ChannelLayout } from './ChannelLayout'
import { ColorInput } from './ColorInput'
import { SelectPopover, Slider, Toggle, percent } from './controls'
import type { Edits } from './edits'
import { formatFault, type OnError } from './faults'
import { useRun } from './run'

type Props = { edits: Edits }

export function WindowSize() {
  const store = useStore()
  const bounds = useProjection(({ state }) => state.window.bounds)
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

  return (
    <>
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
    </>
  )
}

export function LiveStatus({ edits: { send } }: Props) {
  const layout = useProjection(({ state }) => state.preferences.layout)

  return (
    <>
      <h3 className="tco-sec">Live status</h3>
      <Toggle
        label="Always show observed server players"
        checked={layout?.alwaysShowServerStats ?? true}
        disabled={layout === null}
        onChange={value => send({ kind: 'alwaysShowServerStats', value })}
      />
    </>
  )
}

export function ThemeAndFont({ edits: { send } }: Props) {
  const appearance = useProjection(({ state }) => state.preferences.appearance)

  return (
    <>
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
    </>
  )
}

const COLOR_PARTS: readonly { part: ColorPart, label: string, fallback: 'accent' | 'text' | 'background' | 'tabs' | 'frame' | 'lines' | 'helpText' }[] = [
  { part: 'ownName', label: 'Your name', fallback: 'accent' },
  { part: 'otherNames', label: 'Other names', fallback: 'accent' },
  { part: 'messageText', label: 'Message text', fallback: 'text' },
  { part: 'timestamps', label: 'Timestamps', fallback: 'text' },
  { part: 'inputText', label: 'Input text', fallback: 'text' },
  { part: 'inputLine', label: 'Line above input', fallback: 'lines' },
  { part: 'inputIcons', label: 'Input icons', fallback: 'accent' },
  { part: 'helpText', label: 'Help text', fallback: 'helpText' },
  { part: 'tabs', label: 'Tabs', fallback: 'tabs' },
  { part: 'selectedTab', label: 'Selected tab', fallback: 'tabs' },
  { part: 'unreadDots', label: 'Unread dots', fallback: 'accent' },
  { part: 'badges', label: 'Notification badges', fallback: 'accent' },
  { part: 'frame', label: 'Frame', fallback: 'frame' },
  { part: 'lines', label: 'Lines', fallback: 'lines' },
  { part: 'background', label: 'Background', fallback: 'background' },
  { part: 'accent', label: 'Accent', fallback: 'accent' },
  { part: 'popupBackground', label: 'Pop-up background', fallback: 'background' },
  { part: 'popupText', label: 'Pop-up text', fallback: 'text' },
  { part: 'popupAccent', label: 'Pop-up accent', fallback: 'accent' },
  { part: 'popupFrame', label: 'Pop-up frame', fallback: 'accent' },
]

function ColorRow({ label, value, fallback, gradient, onChange }: {
  label: string, value: Paint | null, fallback: string | string[], gradient?: boolean, onChange: (value: Paint | null) => void
}) {
  return (
    <div className="tco-color-row">
      <span>{label}</span>
      <ColorInput label={`${label} color`} resetLabel={`Reset ${label.toLowerCase()} color`}
        value={value} fallback={stopsOf(fallback).map(toHex)} gradient={gradient} onChange={onChange} />
    </div>
  )
}

export function Colors({ edits: { send } }: Props) {
  const { colors, mentionColor } = useProjection(({ state }) => state.preferences.appearance)
  const palette = usePalette()

  function change(part: ColorPart, value: Paint | null) {
    const next = { ...colors }
    if (value) next[part] = value
    else delete next[part]
    send({ kind: 'colors', value: next })
  }
  function resetAll() {
    if (Object.keys(colors).length) send({ kind: 'colors', value: {} })
    if (mentionColor) send({ kind: 'mentionColor', value: null })
  }

  return (
    <>
      <h3 className="tco-sec">Colors</h3>
      <div className="tco-colors">
        {COLOR_PARTS.map(({ part, label, fallback }) => (
          <ColorRow key={part} label={label} value={colors[part] ?? null} gradient={hasGradient(part)}
            fallback={palette[fallback].length ? palette[fallback] : palette.accent}
            onChange={value => change(part, value)} />
        ))}
        <ColorRow label="Mention" value={mentionColor} fallback={palette.accent}
          onChange={value => send({ kind: 'mentionColor', value: value && stopsOf(value)[0] })} />
      </div>
      <p className="tco-note">Colors that the server sends, such as those of donors, always come first.</p>
      <div className="tco-row">
        <button type="button" className="tco-btn" disabled={!mentionColor && !Object.keys(colors).length} onClick={resetAll}>
          Reset all colors
        </button>
      </div>
    </>
  )
}

export function Timestamps({ edits: { send } }: Props) {
  const appearance = useProjection(({ state }) => state.preferences.appearance)

  return (
    <>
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
    </>
  )
}

export function OpacityAndScale({ edits: { send, slider } }: Props) {
  const appearance = useProjection(({ state }) => state.preferences.appearance)

  return (
    <>
      <h3 className="tco-sec">Opacity, scanlines and scale</h3>
      <Slider
        label="Background Opacity"
        min={0}
        max={1}
        step={0.01}
        format={percent}
        {...slider('windowOpacity')}
      />
      <Slider
        label="Text Opacity"
        min={0.3}
        max={1}
        step={0.01}
        format={percent}
        {...slider('textOpacity')}
      />
      <Slider
        label="Scanline Intensity"
        min={0}
        max={1}
        step={0.01}
        format={percent}
        {...slider('scanlineIntensity')}
      />
      <Slider
        label="Scale (font size)"
        min={9}
        max={22}
        step={1}
        format={v => `${v}pt`}
        {...slider('fontSize')}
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
    </>
  )
}

export function IdleBehavior({ edits: { send, slider } }: Props) {
  const fadeWhenIdle = useProjection(({ state }) => state.preferences.fadeWhenIdle)
  const autoHideMode = useProjection(({ state }) => state.preferences.autoHideMode)

  return (
    <>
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
            className={autoHideMode === 'tabs' ? 'tco-btn tco-btn-active' : 'tco-btn'}
            aria-pressed={autoHideMode === 'tabs'}
            onClick={() => send({ kind: 'autoHideMode', value: 'tabs' })}
          >
            COLLAPSE TO TABS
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
        {...slider('idleCollapseSeconds')}
      />
    </>
  )
}

export function Channels({ edits: { send }, onError }: Props & { onError: OnError }) {
  const run = useRun(onError)
  const layout = useProjection(({ state }) => state.preferences.layout)

  return (
    <>
      <h3 className="tco-sec">Channel layout and colors</h3>
      {layout === null ? (
        <p className="tco-note">Sign in to customize channel order, visibility and colors.</p>
      ) : (
        <>
          <ChannelLayout layout={layout} onEdit={value => send({ kind: 'layout', value })} />
          <div className="tco-row">
            <button type="button" className="tco-btn" onClick={() => void run('preferences', { kind: 'resetLayout' })}>
              Reset layout
            </button>
          </div>
        </>
      )}
    </>
  )
}
