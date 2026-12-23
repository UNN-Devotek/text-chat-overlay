import { useState } from 'react'
import { useProjection } from '../ipc/store'
import { Popup } from '../shell/Popup'
import { CLAN, NAMES, availableTabs, channelColor, layoutOf, setColor, setDefault, showTab } from './channels'
import { readable, usePalette } from './contrast'
import { tint } from './FeedRow'
import type { Navigate } from './useNavigation'

const ALERT = 2
const COLOR = /^#[0-9a-f]{6}$/i

function ColorField({ id, color, changed, navigate }: {
  id: number, color: string, changed: boolean, navigate: Navigate
}) {
  const [text, setText] = useState<string | null>(null)
  const valid = text === null || COLOR.test(text)
  return <>
    <input className="color-input" aria-label={`${NAMES[id]} color`} aria-invalid={!valid} maxLength={7} spellCheck={false}
      value={text ?? color.toUpperCase()} onBlur={() => setText(null)} onChange={({ target: { value } }) => {
        setText(value)
        if (COLOR.test(value)) navigate.editLayout(layout => setColor(layout, id, value.toUpperCase()))
      }} />
    <button type="button" className="button" disabled={!changed} aria-label={`Reset ${NAMES[id]} color`}
      onClick={() => {
        setText(null)
        navigate.editLayout(layout => setColor(layout, id, null))
      }}>Reset</button>
  </>
}

export function LayoutDialog({ navigate, opener, onClose, onHide }: {
  navigate: Navigate, opener: Element | null, onClose: () => void, onHide: (id: number) => void
}) {
  const layout = useProjection(({ state }) => layoutOf(state))
  const revealed = useProjection(({ state }) => state.chat.revealed)
  const palette = usePalette()
  const tabs = availableTabs(layout, revealed)
  const close = (run: () => void) => () => {
    onClose()
    run()
  }
  return (
    <Popup at={{ x: innerWidth / 2, y: innerHeight / 2, alignX: 'center', alignY: 'center' }} layer="menu" role="dialog"
      label="Channel layout" className="layout-dialog" opener={opener} onClose={onClose}>
      <h2>Channel layout</h2>
      <p>Drag channel tabs to change their order. Hidden channels leave the combined feed.</p>
      <label className="layout-default">
        Default channel
        <select value={layout.defaultKey ?? ''} onChange={({ target: { value } }) =>
          navigate.editLayout(current => setDefault(current, value ? Number(value) : null))}>
          <option value="">Automatic</option>
          {tabs.map(id => <option key={id} value={id}>{NAMES[id]}</option>)}
        </select>
      </label>
      {[...tabs, CLAN, ALERT].map(id => {
        const color = channelColor(id, layout) ?? palette.accent
        return (
          <div key={id} className="layout-row">
            {id === CLAN || id === ALERT
              ? <span className="tint" style={tint(readable(color, palette))}>{NAMES[id]}</span>
              : <label className="tint" style={tint(readable(color, palette))}>
                <input type="checkbox" checked={!layout.hidden.includes(id)} onChange={({ target }) =>
                  target.checked ? navigate.editLayout(current => showTab(current, id)) : onHide(id)} />
                {NAMES[id]}
              </label>}
            <ColorField id={id} color={color} changed={id in layout.colors} navigate={navigate} />
          </div>
        )
      })}
      <div className="layout-actions">
        <button type="button" className="button" onClick={close(() => navigate.select({ kind: 'combined' }))}>Open combined feed</button>
        <button type="button" className="button" onClick={navigate.resetLayout}>Reset layout and defaults</button>
        <button type="button" className="button" onClick={onClose}>Close</button>
      </div>
    </Popup>
  )
}
