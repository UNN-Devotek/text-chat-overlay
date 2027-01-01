/** How long a later packet waits for a missing one. */
const GAP_MS = 3000

export type Packet<T> = { index: number, message?: T }

/**
 * Delivers the packets of one stream by index. `onLost` tells that one did not arrive or that the stream ended, and
 * nothing follows then.
 * The caller itself limits the wait for the first packet, which can be large and take long.
 */
export function inOrder<T>(deliver: (message: T) => void, onLost: () => void): (packet: Packet<T>) => void {
  const waiting = new Map<number, T>()
  let next = 0
  let gap: ReturnType<typeof setTimeout> | undefined
  const stop = () => {
    clearTimeout(gap)
    next = Infinity
    waiting.clear()
    onLost()
  }
  return ({ index, message }) => {
    if (index < next) return
    if (message === undefined) return stop()
    waiting.set(index, message)
    while (waiting.has(next)) {
      const ready = waiting.get(next)!
      waiting.delete(next)
      next += 1
      clearTimeout(gap)
      gap = undefined
      deliver(ready)
    }
    if (next && waiting.size) gap ??= setTimeout(stop, GAP_MS)
  }
}
