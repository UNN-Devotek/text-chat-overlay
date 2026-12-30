import { useCopy } from '../chat/copy'
import { useModeratorItems } from '../chat/moderation'
import { Menu } from './Popup'

type Target = { x: number, y: number, text: string, name: string | null, scope: Element }

export const selectedText = () => getSelection()?.toString().trim() ?? ''

/** The text under a right click, or null where the page has none to select. */
export function textAt(event: { target: EventTarget | null, clientX: number, clientY: number }): Target | null {
  const target = event.target as Element
  if (target.closest('button, [data-drag]')) return null
  const text = selectedText()
  const name = text ? null : target.closest('li')?.textContent ?? null
  return {
    x: event.clientX, y: event.clientY, text: text || (name ?? ''), name,
    scope: target.closest('.popup, [role="dialog"], .feed') ?? target,
  }
}

export function TextMenu({ target: { x, y, text, name, scope }, onClose }: { target: Target, onClose: () => void }) {
  const { copied, copy } = useCopy(onClose)
  const moderatorItems = useModeratorItems(name)
  const label = name ? `Copy ${name}` : 'Copy'
  return (
    <Menu at={{ x, y }} label="Text" onClose={onClose} items={[
      ...(text ? [{ label: copied ? '✓ COPIED' : label, keepOpen: true, run: () => void copy(label, text) }] : []),
      { label: 'Select all', run: () => getSelection()?.selectAllChildren(scope) },
      ...moderatorItems,
    ]} />
  )
}
