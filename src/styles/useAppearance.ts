import { useLayoutEffect } from 'react'
import { useProjection } from '../ipc/store'
import { dimmed, isLight, readable, rgbParts } from '../chat/contrast'
import type { Appearance, ColorPart } from '../ipc/types'
import './tokens.css'
import './themes.css'
import './base.css'
import { MONOSPACE_FONT, clampRange, resolveFontFamily, scaleZoomValue } from './themes'

const PART_COLORS: Partial<Record<ColorPart, string>> = {
  ownName: '--tco-own-name', otherNames: '--tco-other-names', timestamps: '--tco-time', messageText: '--tco-message',
  inputText: '--tco-input', tabs: '--tco-tab', selectedTab: '--tco-tab-selected',
}
/** Foregrounds of the theme. They stay readable on a background that the player chose. */
const THEME_COLORS = ['--tco-text', '--tco-danger', '--tco-warn', '--tco-caution', '--tco-alarm', '--tco-live']

function applyColors(root: HTMLElement, colors: Appearance['colors']): void {
  const { style } = root
  for (const name of [...Object.values(PART_COLORS), ...THEME_COLORS, '--tco-accent', '--tco-accent-dim', '--tco-bg', '--tco-frame'])
    style.removeProperty(name)
  delete root.dataset.background
  if (!Object.keys(colors).length) return

  const theme = getComputedStyle(root)
  if (colors.background) {
    style.setProperty('--tco-bg', rgbParts(colors.background))
    root.dataset.background = isLight(colors.background) ? 'light' : 'dark'
  }
  const accent = theme.getPropertyValue('--tco-accent')
  const base = { accent, background: theme.getPropertyValue('--tco-bg') }
  const set = (name: string, color: string) => style.setProperty(name, readable(color, base))
  if (colors.background || colors.accent) {
    set('--tco-accent', colors.accent ?? accent)
    style.setProperty('--tco-accent-dim', 'var(--tco-accent)')
  }
  if (colors.background) {
    for (const name of THEME_COLORS) set(name, theme.getPropertyValue(name))
    // The strengths in chat.css are too weak on some backgrounds.
    set('--tco-time', dimmed(theme.getPropertyValue('--tco-text'), base.background, 0.45))
    set('--tco-tab', dimmed(theme.getPropertyValue('--tco-accent'), base.background, 0.72))
  }
  for (const [part, name] of Object.entries(PART_COLORS)) {
    const color = colors[part as ColorPart]
    if (color) set(name, color)
  }
  if (colors.frame) style.setProperty('--tco-frame', colors.frame)
}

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
  applyColors(root, appearance.colors)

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
