import { useLayoutEffect } from 'react'
import { useProjection } from '../ipc/store'
import { dimmed, isLight, readable, rgbParts } from '../chat/contrast'
import type { Appearance, ColorPart, Paint } from '../ipc/types'
import './tokens.css'
import './themes.css'
import './base.css'
import { MONOSPACE_FONT, clampRange, resolveFontFamily, scaleZoomValue } from './themes'

const PART_COLORS: Partial<Record<ColorPart, string>> = {
  ownName: '--tco-own-name', otherNames: '--tco-other-names', timestamps: '--tco-time', messageText: '--tco-message',
  inputText: '--tco-input', helpText: '--tco-help', inputIcons: '--tco-input-icons',
  tabs: '--tco-tab', selectedTab: '--tco-tab-selected', unreadDots: '--tco-unread', badges: '--tco-badge',
}
/** These parts show a gradient. The others take its first color. */
const GRADIENT_PARTS: Partial<Record<ColorPart, string>> = {
  ownName: '--tco-own-name-stops', otherNames: '--tco-other-names-stops', tabs: '--tco-tab-stops',
  selectedTab: '--tco-tab-selected-stops', frame: '--tco-frame-stops', lines: '--tco-line-stops',
  inputLine: '--tco-input-line-stops', helpText: '--tco-help-stops',
  popupFrame: '--tco-popup-frame-stops',
}
export const hasGradient = (part: ColorPart) => part in GRADIENT_PARTS
export const stopsOf = (paint: Paint): string[] => typeof paint === 'string' ? [paint] : paint

/** Foregrounds of the theme. They stay readable on a background that the player chose. */
const THEME_COLORS = ['--tco-text', '--tco-danger', '--tco-warn', '--tco-caution', '--tco-alarm', '--tco-live']
const inPopup = (name: string) => name.replace('--tco-', '--tco-popup-')

function applyColors(root: HTMLElement, colors: Appearance['colors']): void {
  const { style } = root
  const names = [...Object.values(PART_COLORS), ...Object.values(GRADIENT_PARTS), ...THEME_COLORS]
  for (const name of [...names, '--tco-accent', '--tco-accent-dim', '--tco-bg', ...[...THEME_COLORS, '--tco-accent', '--tco-bg'].map(inPopup)])
    style.removeProperty(name)
  delete root.dataset.background
  delete root.dataset.popup
  delete root.dataset.popupBackground
  if (!Object.keys(colors).length) return

  const theme = getComputedStyle(root)
  const themeColors = THEME_COLORS.map(name => [name, theme.getPropertyValue(name)])
  const [background] = stopsOf(colors.background ?? [])
  const [ownAccent] = stopsOf(colors.accent ?? [])
  if (background) {
    style.setProperty('--tco-bg', rgbParts(background))
    root.dataset.background = isLight(background) ? 'light' : 'dark'
  }
  const accent = theme.getPropertyValue('--tco-accent')
  const base = { accent, background: theme.getPropertyValue('--tco-bg') }
  const set = (name: string, color: string) => style.setProperty(name, readable(color, base))
  if (background || ownAccent) {
    set('--tco-accent', ownAccent ?? accent)
    style.setProperty('--tco-accent-dim', 'var(--tco-accent)')
  }
  if (background) {
    for (const [name, color] of themeColors) set(name, color)
    // The strengths in chat.css are too weak on some backgrounds.
    set('--tco-time', dimmed(theme.getPropertyValue('--tco-text'), base.background, 0.45))
    set('--tco-tab', dimmed(theme.getPropertyValue('--tco-accent'), base.background, 0.72))
  }
  for (const [part, name] of Object.entries(PART_COLORS)) {
    const color = colors[part as ColorPart]
    if (color) set(name, stopsOf(color)[0])
  }
  for (const [part, name] of Object.entries(GRADIENT_PARTS)) {
    const color = colors[part as ColorPart]
    if (!color) continue
    // `linear-gradient` needs two colors.
    const stops = stopsOf(color)
    style.setProperty(name, (stops.length === 1 && !(part in PART_COLORS) ? [...stops, ...stops] : stops).join(','))
  }
  applyPopupColors(root, colors, Object.fromEntries(themeColors), { accent: ownAccent ?? accent, background: base.background })
}

function applyPopupColors(
  { style, dataset }: HTMLElement, colors: Appearance['colors'], themeColors: Record<string, string>, chat: { accent: string, background: string },
): void {
  const { popupBackground, popupText, popupAccent } = colors
  if (!popupBackground && !popupText && !popupAccent) return
  dataset.popup = ''
  const [own] = stopsOf(popupBackground ?? [])
  if (own) dataset.popupBackground = isLight(own) ? 'light' : 'dark'
  const base = { accent: stopsOf(popupAccent ?? chat.accent)[0], background: own ? rgbParts(own) : chat.background }
  style.setProperty('--tco-popup-bg', base.background)
  style.setProperty('--tco-popup-accent', readable(base.accent, base))
  const shown = popupText ? { ...themeColors, '--tco-text': stopsOf(popupText)[0] } : themeColors
  for (const [name, color] of Object.entries(shown)) style.setProperty(inPopup(name), readable(color, base))
}

/** From this opacity on, text stays readable over a white picture without an outline. */
const SEE_THROUGH = 0.85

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
  root.toggleAttribute('data-see-through', chromeAlpha < SEE_THROUGH)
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
