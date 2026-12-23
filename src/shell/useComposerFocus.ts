import { useEffect } from 'react'
import { useStore } from '../ipc/store'

const RETRY_MS = [0, 16, 50, 150, 300, 600]
const RELOAD_MS = 800

/** The whisper inbox has a search field in place of the composer. */
const composerElement = () =>
  document.querySelector<HTMLTextAreaElement | HTMLInputElement>('textarea[data-composer], [data-inbox-search]')

export function focusComposer(): boolean {
  const composer = composerElement()
  if (!composer || composer.disabled) return false
  if (document.activeElement !== composer) {
    composer.focus({ preventScroll: true })
    composer.setSelectionRange(composer.value.length, composer.value.length)
  }
  return document.activeElement === composer && document.hasFocus()
}

export function useComposerFocus() {
  const store = useStore()
  useEffect(() => {
    // A window that has the focus while its page starts has lost the focused input to a reload.
    let timers = [setTimeout(() => {
      if (document.hasFocus() && document.activeElement === document.body) attempt()
    }, RELOAD_MS)]
    const cancel = () => {
      timers.forEach(clearTimeout)
      timers = []
    }
    function attempt() {
      if (store.get()?.state.window.panel !== 'none' || focusComposer()) cancel()
    }
    const unsubscribe = store.onAction(({ kind }) => {
      if (kind !== 'focus' && kind !== 'blur') return
      cancel()
      if (kind === 'focus') timers = RETRY_MS.map(delay => setTimeout(attempt, delay))
      else (document.activeElement as HTMLElement | null)?.blur()
    })
    return () => {
      unsubscribe()
      cancel()
    }
  }, [store])
}
