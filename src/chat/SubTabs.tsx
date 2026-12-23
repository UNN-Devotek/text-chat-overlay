import { useMemo, useRef, useState, type KeyboardEvent, type MouseEvent } from 'react'
import { useProjection } from '../ipc/store'
import type { View } from '../ipc/types'
import { Menu, type Anchor } from '../shell/Popup'
import { visualRect } from '../shell/geometry'
import { mentionCounts } from './attention'
import {
  CLAN, NAMES, channelColor, channelView, fallbackView, hideTab, layoutOf, mainTab, moveTab, setDefault, visibleTabs,
} from './channels'
import { readable, usePalette } from './contrast'
import { tint } from './FeedRow'
import { LayoutDialog } from './LayoutDialog'
import { Badge } from './MainTabs'
import type { Navigate } from './useNavigation'
import { useTabDrag } from './useTabDrag'

type TabMenu = { id: number, at: Anchor, opener: HTMLElement }

export function SubTabs({ view, navigate }: { view: View, navigate: Navigate }) {
  const { mentions, dots, revealed } = useProjection(({ state }) => state.chat)
  const rows = useProjection(projection => projection.rows)
  const layout = useProjection(({ state }) => layoutOf(state))
  const hasAccount = useProjection(({ state }) => state.preferences.layout !== null)
  const showDots = useProjection(({ state }) => state.preferences.appearance.showUnreadDots)
  const palette = usePalette()
  const counts = useMemo(() => mentionCounts(rows, mentions), [rows, mentions])
  const [menu, setMenu] = useState<TabMenu | null>(null)
  const [dialog, setDialog] = useState(false)
  const settings = useRef<HTMLButtonElement>(null)

  const clan = mainTab(view) === 'clan'
  const tabs: number[] = clan ? [CLAN] : visibleTabs(layout, revealed)
  const move = (source: number, target: number) =>
    navigate.editLayout(current => moveTab(current, revealed, source, target))
  const { drop, dragged, handlers } = useTabDrag(tabs, move)

  function openMenu(event: MouseEvent | KeyboardEvent, id: number) {
    event.preventDefault()
    if (clan || !hasAccount) return
    const opener = event.currentTarget as HTMLElement
    const { left, bottom } = visualRect(opener)
    const at = 'clientX' in event && event.clientX ? { x: event.clientX, y: event.clientY } : { x: left, y: bottom }
    setMenu({ id, at, opener })
  }
  function hide(id: number) {
    navigate.editLayout(current => hideTab(current, revealed, id))
    if (view.kind === 'channel' && view.id === id) navigate.select(fallbackView(tabs.filter(tab => tab !== id)))
  }

  const index = menu ? tabs.indexOf(menu.id) : -1
  return (
    <div className="sub-tabs" data-drag="" data-tab-row="" {...(!clan && hasAccount && handlers)}>
      {tabs.map(id => {
        const active = view.kind === 'channel' && view.id === id
        const count = counts.get(id)
        return (
          <button key={id} type="button" data-tab={id} aria-current={active} style={tint(readable(channelColor(id, layout), palette))}
            className={`sub-tab tint${active ? ' active' : ''}${drop?.target === id ? ` drop-${drop.side}` : ''}`}
            onClick={() => { if (!dragged()) navigate.select(channelView(id)) }}
            onContextMenu={event => openMenu(event, id)}
            onKeyDown={event => {
              if (event.key === 'ContextMenu' || (event.key === 'F10' && event.shiftKey)) openMenu(event, id)
            }}>
            <Badge count={count?.count ?? 0} label="Jump to mention" onClick={() => count && navigate.jump(count.oldest)} />
            {showDots && !active && dots.includes(id) && <i className="dot" />}
            {NAMES[id]}
          </button>
        )
      })}
      {!clan && hasAccount && (
        <button ref={settings} type="button" className="layout-button" title="Channel layout settings"
          aria-label="Channel layout settings" onClick={() => setDialog(true)}>⋯</button>
      )}
      {menu && index >= 0 && <Menu at={menu.at} opener={menu.opener} label={`${NAMES[menu.id]} tab`} onClose={() => setMenu(null)} items={[
        { label: 'Hide channel', run: () => hide(menu.id) },
        { label: 'Set as default', run: () => navigate.editLayout(current => setDefault(current, menu.id)) },
        { label: 'Move left', disabled: index === 0, run: () => move(menu.id, tabs[index - 1]) },
        { label: 'Move right', disabled: index === tabs.length - 1, run: () => move(menu.id, tabs[index + 1]) },
        { label: 'Channel layout settings', run: () => setDialog(true) },
      ]} />}
      {dialog && <LayoutDialog navigate={navigate} opener={settings.current} onClose={() => setDialog(false)} onHide={hide} />}
    </div>
  )
}
