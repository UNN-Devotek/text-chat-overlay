import { useMemo, useState, type ReactNode } from 'react'
import { sameView, useProjection } from '../ipc/store'
import type { View } from '../ipc/types'
import { visualRect } from '../shell/geometry'
import { Menu } from '../shell/Popup'
import { mentionCounts } from './attention'
import { Badge } from './Badge'
import { usePalette } from './contrast'
import { Letters } from './Letters'
import { ALL, INBOX, NAMES, PM, channelView, layoutOf, moveTab, visibleTabs } from './channels'
import type { Navigate } from './useNavigation'
import { useOverflow } from './useOverflow'
import { useTabDrag } from './useTabDrag'

type Tab = { label: string, view: View, id?: number, count: number, dot: boolean, open?: () => void }

export function ChannelRow({ view, navigate, controls }: { view: View, navigate: Navigate, controls: ReactNode }) {
  const { mentions, unread, dots, revealed } = useProjection(({ state }) => state.chat)
  const rows = useProjection(projection => projection.rows)
  const layout = useProjection(({ state }) => layoutOf(state))
  const hasAccount = useProjection(({ state }) => state.preferences.layout !== null)
  const showDots = useProjection(({ state }) => state.preferences.appearance.showUnreadDots)
  const counts = useMemo(() => mentionCounts(rows, mentions), [rows, mentions])
  const palette = usePalette()
  const [menu, setMenu] = useState<HTMLElement | null>(null)

  const channels = visibleTabs(layout, revealed)
  const tabs: Tab[] = [
    { label: 'All', view: ALL, count: 0, dot: false },
    ...channels.map(id => {
      const mentioned = counts.get(id)
      return {
        id, label: NAMES[id], view: channelView(id), count: mentioned?.count ?? 0, dot: showDots && dots.includes(id),
        open: mentioned && (() => navigate.jump(mentioned.oldest)),
      }
    }),
    { label: NAMES[PM], view: INBOX, count: unread.length, dot: false },
  ]
  const current = view.kind === 'whisper' ? INBOX : view
  const active = Math.max(0, tabs.findIndex(tab => sameView(tab.view, current)))
  const { list, collapsed } = useOverflow(tabs.map(({ label }) => label).join(), active)
  const hidden = collapsed.flatMap(index => tabs[index] ?? [])
  if (menu && !hidden.length) setMenu(null)
  const waiting = hidden.reduce((sum, { count }) => sum + count, 0)
  const { drop, handlers } = useTabDrag(channels, (source, target) =>
    navigate.editLayout(saved => moveTab(saved, source, target)))

  const mark = ({ count, dot, open }: Omit<Tab, 'label' | 'view'>) => <>
    <Badge count={count} label={open ? 'Jump to mention' : `${count} unread`} onClick={open} />
    {dot && !count && <i className="dot" />}
  </>
  /** All tabs share one gradient over their whole row. */
  const name = (label: string, index: number) => {
    const own = index === active ? palette.selectedTab : []
    if (own.length > 1) return <Letters text={label} stops={own} palette={palette} />
    if (own.length || palette.tabs.length < 2) return label
    return <Letters text={label} stops={palette.tabs} palette={palette} from={index / tabs.length} to={(index + 1) / tabs.length} />
  }
  return (
    <nav className="channel-row" data-drag="" data-tab-row="" aria-label="Channels">
      <span className="drag-handle" title="Drag to move the window">
        <svg aria-hidden="true" width="6" height="10" viewBox="0 0 6 10" fill="currentColor">
          {[1, 5, 9].flatMap(y => [1, 5].map(x => <circle key={`${x},${y}`} cx={x} cy={y} r="1" />))}
        </svg>
      </span>
      <div ref={list} className="tabs" {...(hasAccount && handlers)}>
        {tabs.map((tab, index) => {
          const { id, label } = tab
          const fits = !collapsed.includes(index)
          return (
            <div key={label} data-tab={fits ? id : undefined}
              className={`tab-slot${index === active ? ' active' : ''}${fits ? '' : ' collapsed'}${drop && drop.target === id ? ` drop-${drop.side}` : ''}`}>
              <button type="button" aria-current={index === active} className={`tab${index === active ? ' active' : ''}`}
                onClick={() => navigate.select(tab.view)}>
                {mark({ ...tab, dot: tab.dot && index !== active })}
                {name(label, index)}
              </button>
            </div>
          )
        })}
        <div className={`tab-slot${hidden.length ? '' : ' collapsed'}`}>
          <button type="button" className="tab more" title="More channels"
            aria-label="More channels" aria-haspopup="menu" aria-expanded={menu !== null}
            onClick={({ currentTarget }) => setMenu(menu ? null : currentTarget)}>
            {mark({ count: waiting, dot: hidden.some(({ dot }) => dot) })}
            ⋯
          </button>
        </div>
      </div>
      {controls}
      {menu && (
        <Menu at={{ x: visualRect(menu).left, y: visualRect(menu).bottom }} opener={menu} label="More channels"
          onClose={() => setMenu(null)} items={hidden.map(({ label, view, open, count, dot }) => ({
            label, run: () => navigate.select(view), mark: mark({ count, dot, open: open && (() => {
              setMenu(null)
              menu.focus({ preventScroll: true })
              open()
            }) }),
          }))} />
      )}
    </nav>
  )
}
