import type { Row } from '../ipc/types'
import { Menu } from '../shell/Popup'
import { useCopy } from './copy'
import { plainText } from './text'
import { isOwnWhisper } from './whispers'

export type MenuTarget = { row: Row, x: number, y: number }
type Props = {
  target: MenuTarget, onClose: () => void
  /** Null where the view has no composer. */
  onReply: ((name: string) => void) | null
  onWhisper: (peer: string) => void, onIgnore: (sender: string) => void
}

export function MessageMenu({ target: { row, x, y }, onClose, onReply, onWhisper, onIgnore }: Props) {
  const { copied, copy } = useCopy(onClose)
  const { sender } = row
  const player = row.channel !== 2 && sender !== ''
  const others = player && !isOwnWhisper(row)
  const copyItem = (label: string, text: string) =>
    ({ label: copied === label ? '✓ COPIED' : label, keepOpen: true, run: () => void copy(label, text) })
  return (
    <Menu key={row.key} at={{ x, y }} label="Message" onClose={onClose} items={[
      ...(player ? [
        ...(onReply ? [{ label: 'Reply', run: () => onReply(sender) }] : []),
        ...(others ? [{ label: 'Message', run: () => onWhisper(sender) }] : []),
      ] : []),
      copyItem('Copy Message', plainText(row)),
      ...(sender ? [copyItem('Copy Username', sender)] : []),
      ...(others ? [{ label: `Ignore ${sender}`, run: () => onIgnore(sender) }] : []),
    ]} />
  )
}
