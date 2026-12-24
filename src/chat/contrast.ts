import { useMemo, useSyncExternalStore } from 'react'

const MINIMUM = 4.5
const STEPS = 20
type Rgb = [number, number, number]

function parse(color: string): Rgb | null {
  const hex = /^#?([0-9a-f]{2})([0-9a-f]{2})([0-9a-f]{2})$/i.exec(color.trim())
  if (hex) return [parseInt(hex[1], 16), parseInt(hex[2], 16), parseInt(hex[3], 16)]
  const parts = color.trim().split(/[\s,]+/).map(Number)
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
/** `mention` is already readable. */
export type Palette = Base & { mention: string }

/** Blends the color with white or black, only as far as it needs to be readable. */
export function readable(color: string | null, { accent, background }: Base): string {
  const back = parse(background) ?? [0, 0, 0]
  const end: Rgb = contrast([255, 255, 255], back) >= contrast([0, 0, 0], back) ? [255, 255, 255] : [0, 0, 0]
  const start = parse(color ?? accent) ?? end
  let shown = start
  for (let step = 1; contrast(shown, back) < MINIMUM && step <= STEPS; step++)
    shown = start.map((value, i) => Math.round(value + (end[i] - value) * step / STEPS)) as Rgb
  return `rgb(${shown.join(' ')})`
}

function watchTheme(notify: () => void) {
  const observer = new MutationObserver(notify)
  observer.observe(document.documentElement, { attributes: true })
  return () => observer.disconnect()
}

function themeKey() {
  const style = getComputedStyle(document.documentElement)
  return ['--tco-accent', '--tco-bg', '--tco-mention'].map(name => style.getPropertyValue(name)).join('|')
}

export function usePalette(): Palette {
  const theme = useSyncExternalStore(watchTheme, themeKey)
  return useMemo(() => {
    const [accent, background, mention] = theme.split('|')
    const base = { accent, background }
    return { ...base, mention: readable(mention, base) }
  }, [theme])
}
