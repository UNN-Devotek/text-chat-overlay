import { useEffect, useRef } from 'react'
import type { Choice } from './suggestions'

export function SuggestionList({ choices, selected, onSelect, onChoose }: {
  choices: Choice[], selected: number, onSelect: (index: number) => void, onChoose: (index: number) => void
}) {
  const list = useRef<HTMLUListElement>(null)
  useEffect(() => {
    // Newer browsers return a promise, which must not become the cleanup of the effect.
    void list.current?.children[selected]?.scrollIntoView?.({ block: 'nearest' })
  }, [selected, choices])
  return (
    <ul ref={list} className="suggestions" role="listbox" aria-label="Suggestions">
      {choices.map(({ value, detail }, index) => (
        <li key={value} role="option" aria-selected={index === selected}
          onPointerMove={() => { if (index !== selected) onSelect(index) }}
          onMouseDown={event => {
            event.preventDefault()
            onChoose(index)
          }}>
          <b>{value}</b><span>{detail}</span>
        </li>
      ))}
    </ul>
  )
}
