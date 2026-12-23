import { useDeferredValue, useEffect, useMemo, useRef, useState } from 'react'
import { useProjection } from '../ipc/store'
import { Popup, type Anchor } from '../shell/Popup'
import data from './emoji.json'
import { layoutOf } from './channels'

type Emoji = [native: string, words: string]
const CATEGORIES = data as { label: string, emojis: Emoji[] }[]
const WORDS = new Map(CATEGORIES.flatMap(({ emojis }) => emojis))
const NONE: string[] = []

export function EmojiPicker({ at, opener, onClose, onChoose }: {
  at: Anchor, opener: Element | null, onClose: () => void, onChoose: (emoji: string) => void
}) {
  const recent = useProjection(({ state }) => {
    const layout = layoutOf(state)
    return 'recentEmoji' in layout ? layout.recentEmoji : NONE
  })
  const [query, setQuery] = useState('')
  const [painted, setPainted] = useState(false)
  const search = useRef<HTMLInputElement>(null)
  const wanted = useDeferredValue(query.trim().toLowerCase())

  useEffect(() => {
    search.current?.focus()
    // The grid is large. The panel and its search field must appear first.
    let frame = requestAnimationFrame(() => { frame = requestAnimationFrame(() => setPainted(true)) })
    return () => cancelAnimationFrame(frame)
  }, [])

  const sections = useMemo(() => [
    { label: 'Recent', emojis: recent.map((native): Emoji => [native, WORDS.get(native) ?? '']) }, ...CATEGORIES,
  ].map(({ label, emojis }) => ({
    label, emojis: wanted ? emojis.filter(([, words]) => words.includes(wanted)) : emojis,
  })).filter(({ emojis }) => emojis.length), [recent, wanted])

  return (
    <Popup at={at} layer="picker" role="dialog" label="Emoji" className="picker" gap={8} opener={opener} onClose={onClose}>
      <input ref={search} className="search" type="text" placeholder="Search emoji..." aria-label="Search emoji"
        value={query} onChange={({ target }) => setQuery(target.value)} />
      <div className="picker-grid" onClick={({ target }) => {
        const native = (target as Element).closest('button')?.textContent
        if (native) onChoose(native)
      }}>
        {painted && sections.map(({ label, emojis }) => (
          <section key={label} aria-label={label}>
            <h3>{label}</h3>
            {emojis.map(([native, words]) => <button key={native} type="button" title={words}>{native}</button>)}
          </section>
        ))}
        {painted && !sections.length && <p className="empty">No emoji found</p>}
      </div>
    </Popup>
  )
}
