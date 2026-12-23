import { expect, test } from 'vitest'
import config from '../../src-tauri/tauri.conf.json'
import capability from '../../src-tauri/capabilities/overlay.json'
import isolation from '../../src-tauri/isolation/index.html?raw'

test('only the local overlay is selected and no commands are granted', () => {
  expect(config.app.security.capabilities).toEqual([capability.identifier])
  expect(capability.windows).toEqual(['overlay'])
  expect(capability.webviews).toEqual(['overlay'])
  expect(capability).not.toHaveProperty('remote')
  expect(capability.permissions).toEqual([])
})

test('isolation denies unknown commands without dropping the reply callback', () => {
  const frame = {} as { __TAURI_ISOLATION_HOOK__: (message: { cmd: string }) => unknown }
  const script = isolation.match(/<script>([\s\S]+)<\/script>/)?.[1]
  if (!script) throw new Error('Missing isolation hook')
  new Function('window', script)(frame)
  const message = { cmd: 'plugin:opener|open_url', callback: 42 }
  expect(frame.__TAURI_ISOLATION_HOOK__(message)).toEqual({ ...message, cmd: 'denied' })
  const fetch = { cmd: 'plugin:__TAURI_CHANNEL__|fetch' }
  expect(frame.__TAURI_ISOLATION_HOOK__(fetch)).toEqual(fetch)
})
