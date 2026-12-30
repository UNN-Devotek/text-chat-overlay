import { useMemo, useSyncExternalStore } from 'react'

const MINIMUM = 4.5
const STEPS = 20
type Rgb = [number, number, number]

function parse(color: string): Rgb | null {
  // The build shortens colors of the themes, such as #fff.
  const full = color.trim().replace(/^#([0-9a-f])([0-9a-f])([0-9a-f])$/i, '#$1$1$2$2$3$3')
  const hex = /^#?([0-9a-f]{2})([0-9a-f]{2})([0-9a-f]{2})$/i.exec(full)
  if (hex) return [parseInt(hex[1], 16), parseInt(hex[2], 16), parseInt(hex[3], 16)]
  const parts = color.trim().replace(/^rgb\((.*)\)$/, '$1').split(/[\s,]+/).map(Number)
  return parts.length === 3 && parts.every(Number.isFinite) ? parts as Rgb : null
}

function luminance(color: Rgb): number {
  const [r, g, b] = color.map(value => {
    const part = value / 255
    return part <= 0.04045 ? part / 12.92 : ((part + 0.055) / 1.055) ** 2.4
  })
  return 0.2126 * r + 0.7152 * g + 0.0722 * b
}

function contrast(a: Rgb, b: Rgb): number {
  const [light, dark] = [luminance(a), luminance(b)].sort((x, y) => y - x)
  return (light + 0.05) / (dark + 0.05)
}

type Base = { accent: string, background: string }
/** `mention` is already readable. The lists hold the colors of a gradient, one color, or nothing for the default. */
export type Palette = Base & { text: string, mention: string } & Record<
  'ownName' | 'otherNames' | 'tabs' | 'selectedTab' | 'frame' | 'lines' | 'inputLine' | 'helpText', string[]>

const WHITE: Rgb = [255, 255, 255]
const BLACK: Rgb = [0, 0, 0]
const outline = (back: Rgb) => contrast(WHITE, back) >= contrast(BLACK, back) ? BLACK : WHITE

/** Three numbers for `rgb()`, as the theme states its background. */
export const rgbParts = (color: string) => (parse(color) ?? BLACK).join(' ')

export const toHex = (color: string) =>
  `#${(parse(color) ?? BLACK).map(value => value.toString(16).padStart(2, '0')).join('')}`

export const isLight = (background: string) => outline(parse(background) ?? BLACK) === WHITE

const blend = (from: Rgb, to: Rgb, share: number) =>
  from.map((value, i) => Math.round(value + (to[i] - value) * share)) as Rgb
const toCss = (color: Rgb) => `rgb(${color.join(' ')})`

/** The color at a place of a gradient, from 0 to 1. */
export function mixed(stops: readonly string[], place: number): string {
  const position = Math.max(0, Math.min(1, place)) * (stops.length - 1)
  const index = Math.min(Math.floor(position), Math.max(0, stops.length - 2))
  const from = parse(stops[index]) ?? WHITE
  return toCss(blend(from, parse(stops[index + 1] ?? stops[index]) ?? from, position - index))
}

/** The color at the given strength on the background. */
export const dimmed = (color: string, background: string, strength: number) =>
  toCss(blend(parse(background) ?? BLACK, parse(color) ?? WHITE, strength))

/** Blends the color with white or black, only as far as it needs to be readable. */
export function readable(color: string | null, { accent, background }: Base): string {
  const back = parse(background) ?? BLACK
  const end = outline(back) === BLACK ? WHITE : BLACK
  const start = parse(color ?? accent) ?? end
  let shown = start
  for (let step = 1; contrast(shown, back) < MINIMUM && step <= STEPS; step++)
    shown = blend(start, end, step / STEPS)
  return toCss(shown)
}

function watchTheme(notify: () => void) {
  const observer = new MutationObserver(notify)
  observer.observe(document.documentElement, { attributes: true })
  return () => observer.disconnect()
}

function themeKey() {
  const style = getComputedStyle(document.documentElement)
  return ['accent', 'bg', 'text', 'mention', 'own-name-stops', 'other-names-stops', 'tab-stops', 'tab-selected-stops', 'frame-stops', 'line-stops',
    'input-line-stops', 'help-stops']
    .map(name => style.getPropertyValue(`--tco-${name}`)).join('|')
}

export function usePalette(): Palette {
  const theme = useSyncExternalStore(watchTheme, themeKey)
  return useMemo(() => {
    const [accent, background, text, mention, ...lists] = theme.split('|')
    const [ownName, otherNames, tabs, selectedTab, frame, lines, inputLine, helpText] =
      lists.map(list => list.split(',').map(color => color.trim()).filter(Boolean))
    const base = { accent, background }
    return { ...base, text, mention: readable(mention, base), ownName, otherNames, tabs, selectedTab, frame, lines, inputLine, helpText }
  }, [theme])
}
