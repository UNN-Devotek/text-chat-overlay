import { useEffect, useMemo, useRef, type ReactNode } from 'react'
import { useProjection } from '../ipc/store'
import type { View } from '../ipc/types'
import { badge, mentionCounts, total } from './attention'
import { CLAN, channelView, fallbackView, layoutOf, mainTab, visibleTabs, type MainTab } from './channels'
import type { Navigate } from './useNavigation'

const TABS: [MainTab, string][] = [['game', 'Fallout 76'], ['clan', 'Clan'], ['pm', 'PM']]

export function Badge({ count, onClick, label }: { count: number, onClick?: () => void, label: string }) {
  if (!count) return null
  return (
    <span className="badge" title={label} onClick={onClick && (event => {
      event.stopPropagation()
      onClick()
    })}>{badge(count)}</span>
  )
}

export function MainTabs({ view, navigate, controls }: { view: View, navigate: Navigate, controls: ReactNode }) {
  const active = mainTab(view)
  const { mentions, unread, revealed, dots } = useProjection(({ state }) => state.chat)
  const rows = useProjection(projection => projection.rows)
  const layout = useProjection(({ state }) => layoutOf(state))
  const showDots = useProjection(({ state }) => state.preferences.appearance.showUnreadDots)
  const counts = useMemo(() => mentionCounts(rows, mentions), [rows, mentions])
  const tabs = visibleTabs(layout, revealed)
  const game = useRef<View | null>(null)
  if (active === 'game') game.current = view
  const list = useRef<HTMLDivElement>(null)
  useEffect(() => {
    void list.current!.querySelector('.active')?.scrollIntoView?.({ block: 'nearest', inline: 'nearest' })
  }, [active])

  const targets: Record<MainTab, View> = {
    game: game.current?.kind === 'channel' && !tabs.some(id => id === (game.current as { id: number }).id)
      ? fallbackView(tabs) : game.current ?? fallbackView(tabs),
    clan: channelView(CLAN),
    pm: { kind: 'inbox' },
  }
  const badges: Record<MainTab, number> =
    { game: total(counts, tabs), clan: total(counts, [CLAN]), pm: unread.length }

  function openBadge(tab: MainTab) {
    if (tab === 'pm') return navigate.select(targets.pm)
    const channels = tab === 'clan' ? [CLAN] : tabs
    const best = channels.reduce((a, b) => total(counts, [b]) > total(counts, [a]) ? b : a)
    navigate.jump(counts.get(best)!.oldest)
  }

  return (
    <nav className="main-tabs" data-drag="" data-tab-row="" aria-label="Chats">
      <div ref={list} className="main-tabs-list">
        {TABS.filter(([tab]) => tab !== 'clan' || !layout.hidden.includes(CLAN)).map(([tab, label]) => (
          <button key={tab} type="button" className={`main-tab${tab === active ? ' active' : ''}`}
            aria-current={tab === active} onClick={() => navigate.select(targets[tab])}>
            <Badge count={badges[tab]} label={`${badges[tab]} unread`} onClick={() => openBadge(tab)} />
            {tab === 'clan' && active !== 'clan' && showDots && dots.includes(CLAN) && <i className="dot" />}
            {label}
          </button>
        ))}
      </div>
      {controls}
    </nav>
  )
}
