import {
  ALERT, NAMES, channelColor, editable, hideTab, moveTab, orderOf, setColor, setDefault, showTab,
} from '../chat/channels'
import { usePalette } from '../chat/contrast'
import type { Layout, LayoutEdit } from '../ipc/types'
import { ColorInput } from './controls'

export function ChannelLayout({ layout, onEdit }: { layout: Layout, onEdit: (layout: LayoutEdit) => void }) {
  const { accent } = usePalette()
  const order = orderOf(layout)
  const edit = (next: LayoutEdit) => onEdit(editable(next))

  const defaultButton = (id: number | null, name: string) => {
    const isDefault = layout.defaultKey === id
    return (
      <button
        type="button"
        className={isDefault ? 'tco-btn tco-btn-sm tco-btn-active' : 'tco-btn tco-btn-sm'}
        aria-pressed={isDefault}
        aria-label={`Set ${name} as default channel`}
        onClick={() => edit(setDefault(layout, id))}
      >
        {isDefault ? 'Default' : 'Set default'}
      </button>
    )
  }
  const color = (id: number) => (
    <ColorInput
      label={`${NAMES[id]} channel color`}
      resetLabel={`Reset ${NAMES[id]} color`}
      value={layout.colors[id] ?? null}
      fallback={channelColor(id, layout) ?? accent}
      onChange={value => edit(setColor(layout, id, value))}
    />
  )

  return (
    <div className="tco-list" aria-label="Channel layout">
      <div className="tco-chan-row">
        <span className="tco-chan-name">All</span>
        {defaultButton(null, 'All')}
      </div>
      {order.map((id, index) => {
        const name = NAMES[id]
        return (
          <div key={id} className="tco-chan-row">
            <input
              type="checkbox"
              className="tco-checkbox"
              checked={!layout.hidden.includes(id)}
              aria-label={`Show ${name} channel`}
              onChange={e => edit((e.target.checked ? showTab : hideTab)(layout, id))}
            />
            <span className="tco-chan-name">{name}</span>
            <button
              type="button"
              className="tco-btn tco-btn-sm"
              disabled={index === 0}
              aria-label={`Move ${name} left`}
              onClick={() => edit(moveTab(layout, id, order[index - 1]))}
            >
              ←
            </button>
            <button
              type="button"
              className="tco-btn tco-btn-sm"
              disabled={index === order.length - 1}
              aria-label={`Move ${name} right`}
              onClick={() => edit(moveTab(layout, id, order[index + 1]))}
            >
              →
            </button>
            {defaultButton(id, name)}
            {color(id)}
          </div>
        )
      })}
      <div className="tco-chan-row">
        <span className="tco-chan-name">{NAMES[ALERT]}</span>
        {color(ALERT)}
      </div>
    </div>
  )
}
