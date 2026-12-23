import type { Appearance } from '../ipc/types'

export type ThemeId = Appearance['themeId']
export type FontId = Appearance['fontId']

export const SYSTEM_FONT = '"Segoe UI", system-ui, sans-serif'
export const MONOSPACE_FONT = '"Courier New", Courier, monospace'

export const THEMES: readonly { id: ThemeId, label: string }[] = [
  { id: 'fo76-wasteland', label: 'Fallout 76 (amber)' },
  { id: 'vault-tec-green', label: 'Vault-Tec Green' },
  { id: 'amber', label: 'Amber' },
  { id: 'white', label: 'White' },
]

export const FONT_OPTIONS: readonly { id: FontId, label: string, family: string | null }[] = [
  { id: 'theme', label: 'Theme default', family: null },
  { id: 'system', label: 'System sans', family: SYSTEM_FONT },
  { id: 'arial', label: 'Arial', family: 'Arial, "Liberation Sans", sans-serif' },
  { id: 'verdana', label: 'Verdana', family: 'Verdana, "DejaVu Sans", sans-serif' },
  { id: 'mono', label: 'Monospace', family: MONOSPACE_FONT },
]

export const FONT_SAMPLE = 'The quick brown fox — Il1 O0 0123456789 · Café'

export const BASE_FONT_SIZE = 14
export const SCALE_MIN = 0.5
export const SCALE_MAX = 2.5
export const SCALE_UNSET_EPSILON = 0.005

export function themeDefaultFont(themeId: ThemeId): string {
  return themeId === 'fo76-wasteland' ? SYSTEM_FONT : MONOSPACE_FONT
}

export function resolveFontFamily(fontId: string, themeId: ThemeId): string {
  const option = FONT_OPTIONS.find(item => item.id === fontId)
  return option?.family ?? themeDefaultFont(themeId)
}

export function scaleZoomValue(fontSize: number): string {
  if (!Number.isFinite(fontSize)) return ''
  const clamped = Math.max(SCALE_MIN, Math.min(SCALE_MAX, fontSize / BASE_FONT_SIZE))
  return Math.abs(clamped - 1) < SCALE_UNSET_EPSILON ? '' : String(clamped)
}

export function clampRange(value: number, min: number, max: number, fallback: number): number {
  if (!Number.isFinite(value)) return fallback
  return Math.max(min, Math.min(max, value))
}
