import { readFileSync } from 'node:fs'
import { expect, test } from 'vitest'

const source = readFileSync(
  new globalThis.URL('../../../../src-tauri/src/platform/linux/kwin_fullscreen.js', import.meta.url), 'utf8',
)

function signal() {
  const handlers = []
  return { connect: handler => handlers.push(handler), emit: value => handlers.forEach(run => run(value)) }
}

function createWindow(properties) {
  const window = {
    pid: 1, resourceClass: 'other', managed: true, fullScreen: false, minimized: false,
    hidden: false, keepAbove: false, output: 'left', closed: signal(), ...properties,
  }
  for (const name of ['fullScreen', 'output', 'minimized', 'hidden', 'keepAbove']) {
    window[`${name}Changed`] = signal()
  }
  window.set = (name, value) => {
    window[name] = value
    window[`${name}Changed`].emit()
  }
  return window
}

function start(windows, { constrain = true } = {}) {
  const pairs = new Set()
  const unloaded = []
  const timers = []
  const workspace = {
    windowAdded: signal(),
    windowList: () => windows,
    unconstrain: below => pairs.delete(below),
  }
  if (constrain) workspace.constrain = below => pairs.add(below)
  function QTimer() {
    this.timeout = signal()
    this.start = delay => timers.push({ delay, fire: this.timeout.emit })
  }
  const run = new Function(
    'workspace', 'callDBus', 'QTimer', 'overlayPid', 'overlayClass', 'scriptName', source,
  )
  run(workspace, (...call) => unloaded.push(call.at(-1)), QTimer, 42, 'text-chat-overlay', 'script-1')
  return { workspace, pairs, unloaded, timers }
}

const overlayWindow = () => createWindow({
  pid: 42, resourceClass: 'text-chat-overlay', keepAbove: true,
})

test('keeps only shown fullscreen windows of the same output below the overlay', () => {
  const overlay = overlayWindow()
  const game = createWindow({ fullScreen: true })
  const { pairs } = start([game, createWindow({}), overlay])
  expect([...pairs]).toEqual([game])

  for (const [window, name, off, on] of [
    [game, 'fullScreen', false, true],
    [game, 'minimized', true, false],
    [game, 'output', 'right', 'left'],
    [overlay, 'keepAbove', false, true],
    [overlay, 'hidden', true, false],
    [overlay, 'minimized', true, false],
    [overlay, 'output', 'right', 'left'],
  ]) {
    window.set(name, off)
    expect(pairs.size, name).toBe(0)
    window.set(name, on)
    expect(pairs.size, name).toBe(1)
  }
})

test('releases everything and unloads when the overlay closes', () => {
  const overlay = overlayWindow()
  const { pairs, unloaded } = start([createWindow({ fullScreen: true }), overlay])
  overlay.closed.emit()
  expect(pairs.size).toBe(0)
  expect(unloaded).toEqual(['script-1'])
})

test('waits for a late overlay and ignores popups and other processes', () => {
  const popup = createWindow({ pid: 42, resourceClass: 'text-chat-overlay', managed: false, keepAbove: true })
  const foreign = createWindow({ pid: 43, resourceClass: 'text-chat-overlay', keepAbove: true })
  const windows = [popup, foreign, createWindow({ fullScreen: true })]
  const { workspace, pairs, unloaded, timers } = start(windows)
  expect(pairs.size).toBe(0)
  const overlay = overlayWindow()
  windows.push(overlay)
  workspace.windowAdded.emit(overlay)
  expect(pairs.size).toBe(1)
  expect(timers[0].delay).toBe(3000)
  timers[0].fire()
  expect(unloaded).toEqual([])
})

test('unloads without an overlay or without window constraints', () => {
  const missing = start([])
  missing.timers[0].fire()
  expect(missing.unloaded).toEqual(['script-1'])
  const old = start([overlayWindow()], { constrain: false })
  expect(old.unloaded).toEqual(['script-1'])
  expect(old.timers).toEqual([])
})
