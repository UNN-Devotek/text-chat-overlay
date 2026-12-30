/** Hue in degrees, the others from 0 to 1. */
export type Hsv = { h: number, s: number, v: number }

export function toHsv(hex: string): Hsv {
  const [r, g, b] = [1, 3, 5].map(at => parseInt(hex.slice(at, at + 2), 16) / 255)
  const v = Math.max(r, g, b)
  const range = v - Math.min(r, g, b)
  if (!range) return { h: 0, s: 0, v }
  const sector = v === r ? (g - b) / range : v === g ? 2 + (b - r) / range : 4 + (r - g) / range
  return { h: (sector * 60 + 360) % 360, s: range / v, v }
}

export function fromHsv({ h, s, v }: Hsv): string {
  const part = (offset: number) => {
    const k = (offset + h / 60) % 6
    return Math.round(255 * (v - v * s * Math.max(0, Math.min(k, 4 - k, 1))))
  }
  return `#${[5, 3, 1].map(offset => part(offset).toString(16).padStart(2, '0')).join('')}`.toUpperCase()
}
