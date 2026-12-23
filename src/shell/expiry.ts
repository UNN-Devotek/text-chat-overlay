import { useEffect, useState } from 'react'
import { useProjection } from '../ipc/store'

const WARNING_MS = 5 * 60_000
/** `setTimeout` fires longer waits at once. */
const LONGEST_WAIT_MS = 0x7fffffff

/** Text during the last minutes of the sign-in while chat is connected. */
export function useExpiryWarning(): string | null {
  const { selected, choices } = useProjection(({ state }) => state.account)
  const connected = useProjection(({ state }) => state.session.phase === 'connected')
  const expiry = Number(choices.find(({ account: { source, id } }) =>
    source === selected?.source && id === selected.id)?.expiryMs ?? 0)
  const start = expiry - WARNING_MS
  const [now, setNow] = useState(0)
  useEffect(() => {
    if (!connected || now >= expiry) return
    const wait = (now < start ? start : expiry) - Date.now()
    const timer = setTimeout(() => setNow(Date.now()), Math.min(Math.max(0, wait), LONGEST_WAIT_MS))
    return () => clearTimeout(timer)
  }, [connected, expiry, start, now])
  if (!connected || now < start || now >= expiry) return null
  const time = new Date(expiry).toLocaleTimeString([], { hour: 'numeric', minute: '2-digit' })
  return `Your sign-in expires at ${time}. Keep chat connected for automatic renewal.`
}
