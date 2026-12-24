import { useLayoutEffect } from 'react'
import { useProjection } from '../ipc/store'
import type { Appearance } from '../ipc/types'
import './tokens.css'
import './themes.css'
import './base.css'
import { MONOSPACE_FONT, clampRange, resolveFontFamily, scaleZoomValue } from './themes'

export function applyAppearance(appearance: Appearance): void {
  const root = document.documentElement
  const chromeAlpha = clampRange(appearance.windowOpacity, 0, 1, 0.9)
  const textAlpha = clampRange(appearance.textOpacity, 0.3, 1, 1)
  const scanline = clampRange(appearance.scanlineIntensity, 0, 1, 0.08)
  const zoom = scaleZoomValue(appearance.fontSize)
  const font = resolveFontFamily(appearance.fontId, appearance.themeId)

  root.dataset.theme = appearance.themeId
  root.dataset.scanlines = scanline > 0 ? 'on' : 'off'
  root.style.setProperty('--tco-chrome-alpha', String(chromeAlpha))
  root.style.setProperty('--tco-text-alpha', String(textAlpha))
  root.style.setProperty('--tco-scanline', String(scanline))
  root.style.setProperty('--tco-font', font)
  root.toggleAttribute('data-mono', font === MONOSPACE_FONT)
  if (appearance.mentionColor) root.style.setProperty('--tco-mention', appearance.mentionColor)
  else root.style.removeProperty('--tco-mention')

  if (zoom) {
    root.dataset.chatScaled = 'true'
    root.style.setProperty('--tco-chat-zoom', zoom)
  } else {
    delete root.dataset.chatScaled
    root.style.removeProperty('--tco-chat-zoom')
  }
}

export function useAppearance(): void {
  const appearance = useProjection(({ state }) => state.preferences.appearance)
  // Effects of the components may measure the new font.
  useLayoutEffect(() => applyAppearance(appearance), [appearance])
}
