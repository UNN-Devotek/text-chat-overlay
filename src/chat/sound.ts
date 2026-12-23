import type { Store } from '../ipc/store'
import url from './notify.wav'

/** Rust decides when to ping. Chat continues when audio is unavailable. */
export function playPings(store: Store) {
  const audio = new Audio(url)
  return store.onAction(({ kind }) => {
    if (kind !== 'ping') return
    const volume = store.get()?.state.preferences.notifications.notifySoundVolume ?? 0.5
    audio.volume = Math.min(1, Math.max(0, volume))
    audio.currentTime = 0
    audio.play().catch(() => null)
  })
}
