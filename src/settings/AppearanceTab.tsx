import { useEffect, useId, useRef, useState } from 'react'
import type { Change, Layout, LayoutEdit } from '../ipc/types'
import { useProjection, useStore } from '../ipc/store'
import { FONT_OPTIONS, FONT_SAMPLE, THEMES, scaleZoomValue } from '../styles/themes'
import { CLAN_CHANNEL, GAME_CHANNELS, formatFault } from './faults'
import { SelectPopover, Slider, Toggle } from './controls'

const SLIDER_DEBOUNCE_MS = 400

function orderedGameIds(layout: Layout): number[] {
  const known = new Set(GAME_CHANNELS.map(c => c.id))
  const seen = new Set<number>()
  const result: number[] = []
  for (const id of layout.orders.game ?? []) {
    if (known.has(id) && !seen.has(id)) {
      seen.add(id)
      result.push(id)
    }
  }
  for (const ch of GAME_CHANNELS) {
    if (!seen.has(ch.id)) result.push(ch.id)
  }
  return result
}

function toLayoutEdit(layout: Layout): LayoutEdit {
  return {
    orders: { ...layout.orders },
    hidden: [...layout.hidden],
    defaultKey: layout.defaultKey,
    colors: { ...layout.colors },
  }
}

export function AppearanceTab({
  registerFlush,
}: {
  registerFlush: (fn: (() => Promise<void>) | null) => void
}) {
  const store = useStore()
  const appearance = useProjection(({ state }) => state.preferences.appearance)
  const fadeWhenIdle = useProjection(({ state }) => state.preferences.fadeWhenIdle)
  const autoHideMode = useProjection(({ state }) => state.preferences.autoHideMode)
  const idleCollapseSeconds = useProjection(({ state }) => state.preferences.idleCollapseSeconds)
  const layout = useProjection(({ state }) => state.preferences.layout)
  const bounds = useProjection(({ state }) => state.window.bounds)

  const [widthText, setWidthText] = useState(String(bounds.width))
  const [heightText, setHeightText] = useState(String(bounds.height))
  const [sizeStatus, setSizeStatus] = useState<string | null>(null)
  const [sizeBusy, setSizeBusy] = useState(false)
  const [error, setError] = useState<string | null>(null)

  const [drafts, setDrafts] = useState<{
    windowOpacity?: number
    textOpacity?: number
    scanlineIntensity?: number
    fontSize?: number
    idleCollapseSeconds?: number
  }>({})

  const pendingRef = useRef<Map<Change['kind'], Change>>(new Map())
  const timerRef = useRef<ReturnType<typeof setTimeout> | null>(null)

  const widthId = useId()
  const heightId = useId()

  useEffect(() => {
    setWidthText(String(bounds.width))
    setHeightText(String(bounds.height))
  }, [bounds.width, bounds.height])

  async function sendEdit(change: Change) {
    setError(null)
    try {
      await store.call('preferences', { kind: 'edit', change })
    } catch (err) {
      setError(formatFault(err))
    }
  }

  async function flushPending() {
    if (timerRef.current !== null) {
      clearTimeout(timerRef.current)
      timerRef.current = null
    }
    const items = [...pendingRef.current.values()]
    pendingRef.current.clear()
    for (const change of items) {
      await sendEdit(change)
    }
  }

  useEffect(() => {
    registerFlush(flushPending)
    return () => {
      registerFlush(null)
      if (timerRef.current !== null) {
        clearTimeout(timerRef.current)
        timerRef.current = null
      }
    }
  }, [registerFlush])

  function scheduleSlider(change: Change) {
    pendingRef.current.set(change.kind, change)
    if (timerRef.current !== null) clearTimeout(timerRef.current)
    timerRef.current = setTimeout(() => {
      timerRef.current = null
      void flushPending()
    }, SLIDER_DEBOUNCE_MS)
  }

  function previewVisual(kind: 'windowOpacity' | 'textOpacity' | 'scanlineIntensity' | 'fontSize', value: number) {
    const root = document.documentElement
    if (kind === 'windowOpacity') root.style.setProperty('--tco-chrome-alpha', String(value))
    else if (kind === 'textOpacity') root.style.setProperty('--tco-text-alpha', String(value))
    else if (kind === 'scanlineIntensity') {
      root.dataset.scanlines = value > 0 ? 'on' : 'off'
      root.style.setProperty('--tco-scanline', String(value))
    } else if (kind === 'fontSize') {
      const zoom = scaleZoomValue(value)
      if (zoom) {
        root.dataset.chatScaled = 'true'
        root.style.setProperty('--tco-chat-zoom', zoom)
      } else {
        delete root.dataset.chatScaled
        root.style.removeProperty('--tco-chat-zoom')
      }
    }
  }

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

  function updateLayout(next: LayoutEdit) {
    void sendEdit({ kind: 'layout', value: next })
  }

  async function resetLayout() {
    setError(null)
    try {
      await store.call('preferences', { kind: 'resetLayout' })
    } catch (err) {
      setError(formatFault(err))
    }
  }

  const windowOpacity = drafts.windowOpacity ?? appearance.windowOpacity
  const textOpacity = drafts.textOpacity ?? appearance.textOpacity
  const scanlineIntensity = drafts.scanlineIntensity ?? appearance.scanlineIntensity
  const fontSize = drafts.fontSize ?? appearance.fontSize
  const idleSeconds = drafts.idleCollapseSeconds ?? idleCollapseSeconds

  const gameOrder = layout ? orderedGameIds(layout) : []

  function toggleHidden(channelId: number) {
    if (!layout) return
    const edit = toLayoutEdit(layout)
    const isHidden = edit.hidden.includes(channelId)
    edit.hidden = isHidden
      ? edit.hidden.filter(id => id !== channelId)
      : [...edit.hidden, channelId]
    if (!isHidden && edit.defaultKey === channelId) {
      const order = orderedGameIds(layout)
      const visible = order.filter(id => !edit.hidden.includes(id))
      edit.defaultKey = visible.includes(1) ? 1 : (visible[0] ?? null)
    }
    updateLayout(edit)
  }

  function setDefaultChannel(channelId: number) {
    if (!layout) return
    const edit = toLayoutEdit(layout)
    edit.defaultKey = channelId
    edit.hidden = edit.hidden.filter(id => id !== channelId)
    updateLayout(edit)
  }

  function moveChannel(index: number, delta: -1 | 1) {
    if (!layout) return
    const nextOrder = [...gameOrder]
    const target = index + delta
    if (target < 0 || target >= nextOrder.length) return
    const [moved] = nextOrder.splice(index, 1)
    nextOrder.splice(target, 0, moved)
    const edit = toLayoutEdit(layout)
    edit.orders = { ...edit.orders, game: nextOrder }
    updateLayout(edit)
  }

  function setChannelColor(channelId: number, hex: string) {
    if (!layout) return
    const edit = toLayoutEdit(layout)
    edit.colors = { ...edit.colors, [String(channelId)]: hex.toUpperCase() }
    updateLayout(edit)
  }

  function resetChannelColor(channelId: number) {
    if (!layout) return
    const edit = toLayoutEdit(layout)
    const nextColors = { ...edit.colors }
    delete nextColors[String(channelId)]
    edit.colors = nextColors
    updateLayout(edit)
  }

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
        onChange={value => void sendEdit({ kind: 'alwaysShowServerStats', value })}
      />

      <h3 className="tco-sec">Theme and font</h3>
      <SelectPopover
        label="Theme"
        ariaLabel="Theme"
        value={appearance.themeId}
        options={THEMES}
        onChange={value => void sendEdit({ kind: 'themeId', value })}
      />
      <SelectPopover
        label="Font"
        ariaLabel="Chat font"
        value={appearance.fontId}
        options={FONT_OPTIONS}
        onChange={value => void sendEdit({ kind: 'fontId', value })}
      />
      <div
        className="tco-font-preview"
        data-font-id={appearance.fontId}
        aria-label="Font preview"
      >
        {FONT_SAMPLE}
      </div>

      <h3 className="tco-sec">Opacity, scanlines and scale</h3>
      <Slider
        label="Background Opacity"
        min={0}
        max={1}
        step={0.01}
        value={windowOpacity}
        format={v => `${Math.round(v * 100)}%`}
        onInput={value => {
          setDrafts(d => ({ ...d, windowOpacity: value }))
          previewVisual('windowOpacity', value)
          scheduleSlider({ kind: 'windowOpacity', value })
        }}
        onCommit={value => {
          setDrafts(d => ({ ...d, windowOpacity: undefined }))
          pendingRef.current.set('windowOpacity', { kind: 'windowOpacity', value })
          void flushPending()
        }}
      />
      <Slider
        label="Text Opacity"
        min={0.3}
        max={1}
        step={0.01}
        value={textOpacity}
        format={v => `${Math.round(v * 100)}%`}
        onInput={value => {
          setDrafts(d => ({ ...d, textOpacity: value }))
          previewVisual('textOpacity', value)
          scheduleSlider({ kind: 'textOpacity', value })
        }}
        onCommit={value => {
          setDrafts(d => ({ ...d, textOpacity: undefined }))
          pendingRef.current.set('textOpacity', { kind: 'textOpacity', value })
          void flushPending()
        }}
      />
      <Slider
        label="Scanline Intensity"
        min={0}
        max={1}
        step={0.01}
        value={scanlineIntensity}
        format={v => `${Math.round(v * 100)}%`}
        onInput={value => {
          setDrafts(d => ({ ...d, scanlineIntensity: value }))
          previewVisual('scanlineIntensity', value)
          scheduleSlider({ kind: 'scanlineIntensity', value })
        }}
        onCommit={value => {
          setDrafts(d => ({ ...d, scanlineIntensity: undefined }))
          pendingRef.current.set('scanlineIntensity', { kind: 'scanlineIntensity', value })
          void flushPending()
        }}
      />
      <Slider
        label="Scale (font size)"
        min={9}
        max={22}
        step={1}
        value={fontSize}
        format={v => `${v}pt`}
        onInput={value => {
          setDrafts(d => ({ ...d, fontSize: value }))
          previewVisual('fontSize', value)
          scheduleSlider({ kind: 'fontSize', value })
        }}
        onCommit={value => {
          setDrafts(d => ({ ...d, fontSize: undefined }))
          pendingRef.current.set('fontSize', { kind: 'fontSize', value })
          void flushPending()
        }}
      />
      <Toggle
        label="Show footer hints (keybind bar at the bottom)"
        checked={appearance.showHints}
        onChange={value => void sendEdit({ kind: 'showHints', value })}
      />
      <Toggle
        label="Show unread channel dots"
        checked={appearance.showUnreadDots}
        onChange={value => void sendEdit({ kind: 'showUnreadDots', value })}
      />

      <h3 className="tco-sec">Idle behavior</h3>
      <Toggle
        label="Auto-hide chat when idle"
        checked={fadeWhenIdle}
        onChange={value => void sendEdit({ kind: 'fadeWhenIdle', value })}
      />
      <div className="tco-row">
        <span className="tco-lbl">Auto-hide mode</span>
        <div className="tco-inline-actions" role="group" aria-label="Auto-hide mode">
          <button
            type="button"
            className={autoHideMode === 'subtabs' ? 'tco-btn tco-btn-active' : 'tco-btn'}
            aria-pressed={autoHideMode === 'subtabs'}
            onClick={() => void sendEdit({ kind: 'autoHideMode', value: 'subtabs' })}
          >
            SUB-TABS COLLAPSE
          </button>
          <button
            type="button"
            className={autoHideMode === 'full' ? 'tco-btn tco-btn-active' : 'tco-btn'}
            aria-pressed={autoHideMode === 'full'}
            onClick={() => void sendEdit({ kind: 'autoHideMode', value: 'full' })}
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
        value={idleSeconds}
        format={v => `${v}s`}
        onInput={value => {
          setDrafts(d => ({ ...d, idleCollapseSeconds: value }))
          scheduleSlider({ kind: 'idleCollapseSeconds', value })
        }}
        onCommit={value => {
          setDrafts(d => ({ ...d, idleCollapseSeconds: undefined }))
          pendingRef.current.set('idleCollapseSeconds', { kind: 'idleCollapseSeconds', value })
          void flushPending()
        }}
      />

      <h3 className="tco-sec">Timestamps</h3>
      <Toggle
        label="Show message timestamps"
        checked={appearance.showTimestamps}
        onChange={value => void sendEdit({ kind: 'showTimestamps', value })}
      />
      {appearance.showTimestamps && (
        <div className="tco-row">
          <span className="tco-lbl">Time format</span>
          <div className="tco-inline-actions" role="group" aria-label="Time format">
            <button
              type="button"
              className={appearance.timestampFormat === '12h' ? 'tco-btn tco-btn-active' : 'tco-btn'}
              aria-pressed={appearance.timestampFormat === '12h'}
              onClick={() => void sendEdit({ kind: 'timestampFormat', value: '12h' })}
            >
              12-hour
            </button>
            <button
              type="button"
              className={appearance.timestampFormat === '24h' ? 'tco-btn tco-btn-active' : 'tco-btn'}
              aria-pressed={appearance.timestampFormat === '24h'}
              onClick={() => void sendEdit({ kind: 'timestampFormat', value: '24h' })}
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
          <div className="tco-list" aria-label="Channel layout">
            {gameOrder.map((id, index) => {
              const meta = GAME_CHANNELS.find(c => c.id === id)
              if (!meta) return null
              const visible = !layout.hidden.includes(id)
              const isDefault = layout.defaultKey === id
              const customColor = layout.colors[String(id)]
              const colorValue = (customColor ?? meta.defaultColor ?? '#C8A840').toLowerCase()
              return (
                <div key={id} className="tco-chan-row">
                  <input
                    type="checkbox"
                    className="tco-checkbox"
                    checked={visible}
                    aria-label={`Show ${meta.label} channel`}
                    onChange={() => toggleHidden(id)}
                  />
                  <span className="tco-chan-name">{meta.label}</span>
                  <button
                    type="button"
                    className="tco-btn tco-btn-sm"
                    disabled={index === 0}
                    aria-label={`Move ${meta.label} left`}
                    onClick={() => moveChannel(index, -1)}
                  >
                    ←
                  </button>
                  <button
                    type="button"
                    className="tco-btn tco-btn-sm"
                    disabled={index === gameOrder.length - 1}
                    aria-label={`Move ${meta.label} right`}
                    onClick={() => moveChannel(index, 1)}
                  >
                    →
                  </button>
                  <button
                    type="button"
                    className={isDefault ? 'tco-btn tco-btn-sm tco-btn-active' : 'tco-btn tco-btn-sm'}
                    aria-pressed={isDefault}
                    aria-label={`Set ${meta.label} as default channel`}
                    onClick={() => setDefaultChannel(id)}
                  >
                    {isDefault ? 'Default' : 'Set default'}
                  </button>
                  <input
                    type="color"
                    className="tco-color-input"
                    aria-label={`${meta.label} channel color`}
                    value={colorValue}
                    onChange={e => setChannelColor(id, e.target.value)}
                  />
                  {customColor && (
                    <button
                      type="button"
                      className="tco-btn tco-btn-sm"
                      aria-label={`Reset ${meta.label} color`}
                      onClick={() => resetChannelColor(id)}
                    >
                      Reset
                    </button>
                  )}
                </div>
              )
            })}

            {(() => {
              const id = CLAN_CHANNEL.id
              const visible = !layout.hidden.includes(id)
              const customColor = layout.colors[String(id)]
              const colorValue = (customColor ?? '#C8A840').toLowerCase()
              return (
                <div className="tco-chan-row">
                  <input
                    type="checkbox"
                    className="tco-checkbox"
                    checked={visible}
                    aria-label={`Show ${CLAN_CHANNEL.label} channel`}
                    onChange={() => toggleHidden(id)}
                  />
                  <span className="tco-chan-name">{CLAN_CHANNEL.label}</span>
                  <input
                    type="color"
                    className="tco-color-input"
                    aria-label={`${CLAN_CHANNEL.label} channel color`}
                    value={colorValue}
                    onChange={e => setChannelColor(id, e.target.value)}
                  />
                  {customColor && (
                    <button
                      type="button"
                      className="tco-btn tco-btn-sm"
                      aria-label={`Reset ${CLAN_CHANNEL.label} color`}
                      onClick={() => resetChannelColor(id)}
                    >
                      Reset
                    </button>
                  )}
                </div>
              )
            })()}
          </div>

          <div className="tco-row">
            <button type="button" className="tco-btn" onClick={() => void resetLayout()}>
              Reset layout
            </button>
          </div>
        </>
      )}

      {error && <div className="tco-inline-err" role="alert">{error}</div>}
    </div>
  )
}
