// @vitest-environment jsdom
import { act } from 'react'
import { createRoot } from 'react-dom/client'
import { describe, expect, test } from 'vitest'
import type { Backend } from '../../../src/ipc/backend'
import { state as sample } from '../ipc/fixtures'
import { StoreContext, createStore } from '../../../src/ipc/store'
import type { Appearance, State } from '../../../src/ipc/types'
import { resolveFontFamily, scaleZoomValue } from '../../../src/styles/themes'
import { useAppearance } from '../../../src/styles/useAppearance'

function mountAppearance(appearance: Partial<Appearance>) {
  const initial: State = structuredClone(sample)
  initial.preferences.appearance = { ...initial.preferences.appearance, ...appearance }
  const backend: Backend = {
    async call() {
      return null as never
    },
    async subscribe(listener) {
      listener({ accountGeneration: '1', kind: 'snapshot', state: initial, rows: [], drafts: [] })
    },
  }
  const store = createStore(backend)
  void store.start()

  function Harness() {
    useAppearance()
    return null
  }

  const host = document.createElement('div')
  document.body.append(host)
  const root = createRoot(host)
  act(() => {
    root.render(
      <StoreContext.Provider value={store}>
        <Harness />
      </StoreContext.Provider>,
    )
  })
  return () => {
    act(() => root.unmount())
    host.remove()
  }
}

describe('useAppearance', () => {
  test('applies theme, font, opacity, scanlines and chat scale to document root', () => {
    const unmount = mountAppearance({
      themeId: 'vault-tec-green',
      fontId: 'theme',
      fontSize: 18,
      windowOpacity: 0.75,
      textOpacity: 0.2,
      scanlineIntensity: 0.25,
    })

    const el = document.documentElement
    expect(el.dataset.theme).toBe('vault-tec-green')
    expect(el.dataset.scanlines).toBe('on')
    expect(el.style.getPropertyValue('--tco-chrome-alpha')).toBe('0.75')
    expect(el.style.getPropertyValue('--tco-text-alpha')).toBe('0.3')
    expect(el.style.getPropertyValue('--tco-scanline')).toBe('0.25')
    expect(el.style.getPropertyValue('--tco-font')).toContain('Courier New')
    expect(el.dataset.chatScaled).toBe('true')
    expect(Number(el.style.getPropertyValue('--tco-chat-zoom'))).toBeCloseTo(18 / 14, 4)

    unmount()
  })

  test('disables scanlines at zero and unsets zoom at 14pt', () => {
    const unmount = mountAppearance({
      themeId: 'fo76-wasteland',
      fontId: 'theme',
      fontSize: 14,
      scanlineIntensity: 0,
    })

    const el = document.documentElement
    expect(el.dataset.theme).toBe('fo76-wasteland')
    expect(el.dataset.scanlines).toBe('off')
    expect(el.dataset.chatScaled).toBeUndefined()
    expect(el.style.getPropertyValue('--tco-chat-zoom')).toBe('')
    expect(el.style.getPropertyValue('--tco-font')).toContain('Segoe UI')

    unmount()
  })

  test('font resolution and scale clamping handle invalid and extreme values', () => {
    expect(resolveFontFamily('unknown', 'amber')).toContain('Courier New')
    expect(resolveFontFamily('arial', 'amber')).toContain('Liberation Sans')
    expect(resolveFontFamily('verdana', 'amber')).toContain('DejaVu Sans')
    expect(scaleZoomValue(14)).toBe('')
    expect(scaleZoomValue(1)).toBe('0.5')
    expect(scaleZoomValue(100)).toBe('2.5')
  })
})
