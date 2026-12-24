import { useEffect, useRef, useState } from 'react'
import { useShell } from '../shell/surface'

const FLASH_MS = 1200

/** `copied` is the label of the last successful copy while its confirmation shows. */
export function useCopy(onDone: () => void) {
  const { notify } = useShell()
  const [copied, setCopied] = useState<string | null>(null)
  const timer = useRef<ReturnType<typeof setTimeout>>(undefined)
  const attempt = useRef(0)
  useEffect(() => () => {
    attempt.current++
    clearTimeout(timer.current)
  }, [])
  async function copy(label: string, text: string) {
    const current = ++attempt.current
    clearTimeout(timer.current)
    try {
      await navigator.clipboard.writeText(text)
    } catch {
      if (current !== attempt.current) return
      notify('Could not copy to the clipboard.')
      return onDone()
    }
    if (current !== attempt.current) return
    setCopied(label)
    timer.current = setTimeout(onDone, FLASH_MS)
  }
  return { copied, copy }
}
