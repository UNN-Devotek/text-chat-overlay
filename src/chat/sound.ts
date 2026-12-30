import type { Store } from '../ipc/store'
import type { MessageSound, NotificationSound } from '../ipc/types'

type Choice<T> = { id: T, label: string }
const NONE = { id: 'none', label: 'None' } as const

/** An id is the name of the file. */
export const MESSAGE_SOUNDS: readonly Choice<MessageSound>[] = [
  NONE,
  { id: 'terminal-key', label: 'Terminal keys' },
  { id: 'terminal-scroll', label: 'Terminal scroll' },
  { id: 'typewriter-key', label: 'Typewriter' },
  { id: 'menu-tick', label: 'Menu tick' },
  { id: 'relay-switch', label: 'Relay switch' },
  { id: 'bottle-cap', label: 'Bottle cap' },
  { id: 'geiger-ticks', label: 'Geiger ticks' },
]
export const NOTIFICATION_SOUNDS: readonly Choice<NotificationSound>[] = [
  NONE,
  { id: 'terminal-confirm', label: 'Terminal confirm' },
  { id: 'terminal-alert', label: 'Terminal alert' },
  { id: 'teletype', label: 'Teletype' },
  { id: 'bottle-caps', label: 'Bottle caps' },
  { id: 'geiger-burst', label: 'Geiger burst' },
  { id: 'radio-tune', label: 'Radio tune' },
  { id: 'brass-bell', label: 'Brass bell' },
]

const files = import.meta.glob<string>('../../assets/sounds/*/*.wav', { eager: true, query: '?url', import: 'default' })
const urls = new Map(Object.entries(files).map(([path, url]) => [path.replace(/^.*\/(.+)\.wav$/, '$1'), url]))

// WebKitGTK blocks the page for seconds when it loads its first player.
const players = new Map<string, HTMLAudioElement>()

/** The page continues when audio is unavailable. */
export function playSound(sound: MessageSound | NotificationSound, volume: number) {
  const url = urls.get(sound)
  if (!url || volume <= 0) return
  const player = players.get(sound) ?? new Audio(url)
  players.set(sound, player)
  player.volume = Math.min(1, volume)
  player.currentTime = 0
  player.play().catch(() => null)
}

/** Rust decides when to play. */
export function playCues(store: Store) {
  const unsubscribe = store.onAction(action => {
    if (action.kind !== 'sound') return
    const { messageSound, messageVolume, notificationSound, notificationVolume } = store.get()!.state.preferences.notifications
    if (action.cue === 'message') playSound(messageSound, messageVolume)
    else playSound(notificationSound, notificationVolume)
  })
  return () => {
    unsubscribe()
    for (const player of players.values()) player.pause()
    players.clear()
  }
}
