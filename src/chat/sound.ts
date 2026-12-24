import type { Store } from '../ipc/store'
import url from './notify.wav'

/** Rust decides when to ping. Chat continues when audio is unavailable. */
export function playPings(store: Store) {
  // WebKitGTK blocks the page for seconds when it loads its first player.
  let audio: HTMLAudioElement | undefined
  const unsubscribe = store.onAction(({ kind }) => {
    if (kind !== 'ping') return
    const volume = store.get()?.state.preferences.notifications.notifySoundVolume ?? 0.5
    if (volume <= 0) return
    audio ??= new Audio(url)
    audio.volume = Math.min(1, volume)
    audio.currentTime = 0
    audio.play().catch(() => null)
  })
  return () => {
    unsubscribe()
    audio?.pause()
  }
}
