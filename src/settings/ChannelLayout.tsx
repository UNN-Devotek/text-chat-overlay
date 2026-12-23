import {
  BRIDGED, CLAN, NAMES, availableTabs, channelColor, editable, hideTab, moveTab, setColor, setDefault, showTab,
} from '../chat/channels'
import { usePalette } from '../chat/contrast'
import { useProjection } from '../ipc/store'
import type { Layout, LayoutEdit } from '../ipc/types'

export function ChannelLayout({ layout, onEdit }: { layout: Layout, onEdit: (layout: LayoutEdit) => void }) {
  const revealed = useProjection(({ state }) => state.chat.revealed)
  const { accent } = usePalette()
  const order = availableTabs(layout, BRIDGED)
  const edit = (next: LayoutEdit) => onEdit(editable(next))

  return (
    <div className="tco-list" aria-label="Channel layout">
      {[...order, CLAN].map((id, index) => {
        const name = NAMES[id]
        const isDefault = layout.defaultKey === id
        return (
          <div key={id} className="tco-chan-row">
            <input
              type="checkbox"
              className="tco-checkbox"
              checked={!layout.hidden.includes(id)}
              aria-label={`Show ${name} channel`}
              onChange={e => edit(e.target.checked ? showTab(layout, id) : hideTab(layout, revealed, id))}
            />
            <span className="tco-chan-name">{name}</span>
            {id !== CLAN && (
              <>
                <button
                  type="button"
                  className="tco-btn tco-btn-sm"
                  disabled={index === 0}
                  aria-label={`Move ${name} left`}
                  onClick={() => edit(moveTab(layout, BRIDGED, id, order[index - 1]))}
                >
                  ←
                </button>
                <button
                  type="button"
                  className="tco-btn tco-btn-sm"
                  disabled={index === order.length - 1}
                  aria-label={`Move ${name} right`}
                  onClick={() => edit(moveTab(layout, BRIDGED, id, order[index + 1]))}
                >
                  →
                </button>
                <button
                  type="button"
                  className={isDefault ? 'tco-btn tco-btn-sm tco-btn-active' : 'tco-btn tco-btn-sm'}
                  aria-pressed={isDefault}
                  aria-label={`Set ${name} as default channel`}
                  onClick={() => edit(setDefault(layout, id))}
                >
                  {isDefault ? 'Default' : 'Set default'}
                </button>
              </>
            )}
            <input
              type="color"
              className="tco-color-input"
              aria-label={`${name} channel color`}
              value={(channelColor(id, layout) ?? accent).toLowerCase()}
              onChange={e => edit(setColor(layout, id, e.target.value.toUpperCase()))}
            />
            {layout.colors[id] && (
              <button
                type="button"
                className="tco-btn tco-btn-sm"
                aria-label={`Reset ${name} color`}
                onClick={() => edit(setColor(layout, id, null))}
              >
                Reset
              </button>
            )}
          </div>
        )
      })}
    </div>
  )
}
