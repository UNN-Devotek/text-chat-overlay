export function Badge({ count, onClick, label }: { count: number, onClick?: () => void, label: string }) {
  if (!count) return null
  return (
    <span className="badge" title={label} onClick={onClick && (event => {
      event.stopPropagation()
      onClick()
    })}>{count > 9 ? '9+' : count}</span>
  )
}
