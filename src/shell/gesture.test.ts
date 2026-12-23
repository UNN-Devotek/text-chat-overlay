// @vitest-environment jsdom
import { expect, test, vi } from 'vitest'
import type { Store } from '../ipc/store'
import { startGesture } from './gesture'

test.each([['pointerup', ['begin', 'end']], ['blur', ['begin']]])(
  'a native move that meets %s before it starts sends %j',
  async (type, kinds) => {
    const header = Object.assign(document.body.appendChild(document.createElement('header')), {
      setPointerCapture: vi.fn(),
      hasPointerCapture: () => false,
    })
    const call = vi.fn<(command: string, gesture: { kind: string }) => Promise<string>>(async () => 'native')
    header.addEventListener('pointerdown', event => {
      void startGesture({ call } as unknown as Store, event as PointerEvent, 'drag')
    })
    header.dispatchEvent(new MouseEvent('pointerdown'))
    ;(type === 'blur' ? window : header).dispatchEvent(new Event(type))
    await vi.waitFor(() => expect(call.mock.calls.map(([, gesture]) => gesture.kind)).toEqual(kinds))
    await Promise.resolve()
    expect(call).toHaveBeenCalledTimes(kinds.length)
  },
)
