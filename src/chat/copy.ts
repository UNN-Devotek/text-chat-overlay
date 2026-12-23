import { useState } from 'react'
import { useShell } from '../shell/surface'

const FLASH_MS = 1200

/** `copied` is the label of the last successful copy while its confirmation shows. */
export function useCopy(onDone: () => void) {
  const { notify } = useShell()
  const [copied, setCopied] = useState<string | null>(null)
  async function copy(label: string, text: string) {
    try {
      await navigator.clipboard.writeText(text)
    } catch {
      notify('Could not copy to the clipboard.')
      return onDone()
    }
    setCopied(label)
    setTimeout(onDone, FLASH_MS)
  }
  return { copied, copy }
}
