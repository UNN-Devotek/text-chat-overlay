// @vitest-environment jsdom
import { render, waitFor, fireEvent } from '@testing-library/react'
import { expect, test, vi } from 'vitest'
import { createFake } from '../fake/backend'
import { RangeProbe, StartupProbes } from '../../../src/ipc/Probes'
import { createStore, StoreContext } from '../../../src/ipc/store'

test.each([
  ['dev', true, 5], ['prod', true, 0], ['dev', false, 0],
] as const)('capture only enabled Dev commits (%s, %s)', async (channel, profiling, count) => {
  const fake = createFake(3)
  fake.set('build', { channel, profiling })
  fake.set('session', { phase: 'connected' })
  fake.set('account', { status: 'ready' })
  fake.set('window', { panel: 'none' })
  const store = createStore(fake.backend)
  await store.start()
  const call = vi.spyOn(fake.backend, 'call')
  const view = render(<StoreContext value={store}>
    <StartupProbes />
    <RangeProbe rows={fake.rows()} start={1} end={3} />
  </StoreContext>)
  expect(call).not.toHaveBeenCalled()
  await waitFor(() => expect(call).toHaveBeenCalledTimes(count))
  if (count) {
    fireEvent.keyDown(window, { key: 'F8' })
    await waitFor(() => expect(call).toHaveBeenCalledTimes(count + 2))
    expect(call).toHaveBeenLastCalledWith('probe', expect.objectContaining({ mark: 'sync', count: 1 }), '1')
  }
  if (count) expect(call).toHaveBeenCalledWith('probe', expect.objectContaining({
    mark: 'rangeCommit', first: '2', last: '3', count: 2,
  }), '1')
  view.unmount()
})
