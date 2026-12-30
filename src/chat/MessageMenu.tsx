import { useState } from 'react'
import type { Row } from '../ipc/types'
import { Menu } from '../shell/Popup'
import { selectedText } from '../shell/TextMenu'
import { ALERT } from './channels'
import { useCopy } from './copy'
import { useModeratorItems, useOwnName } from './moderation'
import { plainText } from './text'
import { isOwnWhisper, visibleName } from './whispers'

export type MenuTarget = { row: Row, x: number, y: number }
type Props = {
  target: MenuTarget, onClose: () => void
  onReply: (name: string) => void
  onWhisper: (peer: string) => void, onIgnore: (sender: string) => void
}

export function MessageMenu({ target: { row, x, y }, onClose, onReply, onWhisper, onIgnore }: Props) {
  const { copied, copy } = useCopy(onClose)
  const [selection] = useState(selectedText)
  const own = isOwnWhisper(row)
  const name = own ? visibleName(row.peer!) : row.sender
  const player = row.channel !== ALERT && name !== ''
  const ownName = useOwnName()
  const others = player && !own && name.toLowerCase() !== ownName
  const moderatorItems = useModeratorItems(others ? name : null)
  const copyItem = (label: string, text: string) =>
    ({ label: copied === label ? '✓ COPIED' : label, keepOpen: true, run: () => void copy(label, text) })
  return (
    <Menu at={{ x, y }} label="Message" onClose={onClose} items={[
      ...(selection ? [copyItem('Copy', selection)] : []),
      ...(player ? [
        { label: 'Reply', run: () => onReply(name) },
        ...(others ? [{ label: 'Message', run: () => onWhisper(row.peer ?? name) }] : []),
      ] : []),
      copyItem('Copy Message', plainText(row)),
      ...(player ? [copyItem('Copy Username', name)] : []),
      ...(others ? [{ label: `Ignore ${name}`, run: () => onIgnore(name) }] : []),
      ...moderatorItems,
    ]} />
  )
}
