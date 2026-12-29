export type Tab<Id> = { id: Id, label: string }

export function TabBar<Id extends string>({ label, tabs, selected, onSelect }: {
  label: string, tabs: readonly Tab<Id>[], selected: Id, onSelect: (id: Id) => void
}) {
  return (
    <div className="tco-nav" role="tablist" aria-label={label}>
      {tabs.map((tab, index) => (
        <button
          key={tab.id}
          type="button"
          role="tab"
          aria-selected={selected === tab.id}
          tabIndex={selected === tab.id ? 0 : -1}
          className={selected === tab.id ? 'tco-navbtn active' : 'tco-navbtn'}
          onClick={() => onSelect(tab.id)}
          onKeyDown={e => {
            if (e.key === 'ArrowRight' || e.key === 'ArrowLeft') {
              e.preventDefault()
              const next = (index + (e.key === 'ArrowRight' ? 1 : -1) + tabs.length) % tabs.length
              onSelect(tabs[next].id)
              ;(e.currentTarget.parentElement!.children[next] as HTMLElement).focus()
            }
          }}
        >
          {tab.label}
        </button>
      ))}
    </div>
  )
}
