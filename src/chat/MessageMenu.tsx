import type { Row } from '../ipc/types'
import { Menu } from '../shell/Popup'
import { useCopy } from './copy'
import { plainText } from './text'
import { isOwnWhisper, visibleName } from './whispers'

export type MenuTarget = { row: Row, x: number, y: number }
type Props = {
  target: MenuTarget, onClose: () => void
  /** Null where the view has no composer. */
  onReply: ((name: string) => void) | null
  onWhisper: (peer: string) => void, onIgnore: (sender: string) => void
}

export function MessageMenu({ target: { row, x, y }, onClose, onReply, onWhisper, onIgnore }: Props) {
  const { copied, copy } = useCopy(onClose)
  const own = isOwnWhisper(row)
  const name = own ? visibleName(row.peer!) : row.sender
  const player = row.channel !== 2 && name !== ''
  const others = player && !own
  const copyItem = (label: string, text: string) =>
    ({ label: copied === label ? '✓ COPIED' : label, keepOpen: true, run: () => void copy(label, text) })
  return (
    <Menu key={row.key} at={{ x, y }} label="Message" onClose={onClose} items={[
      ...(player ? [
        ...(onReply ? [{ label: 'Reply', run: () => onReply(name) }] : []),
        ...(others ? [{ label: 'Message', run: () => onWhisper(name) }] : []),
      ] : []),
      copyItem('Copy Message', plainText(row)),
      ...(name ? [copyItem('Copy Username', name)] : []),
      ...(others ? [{ label: `Ignore ${name}`, run: () => onIgnore(name) }] : []),
    ]} />
  )
}
