import type { Appearance } from '../ipc/types'

export type ThemeId = Appearance['themeId']
type FontId = Appearance['fontId']

const SYSTEM_FONT = '"Segoe UI", system-ui, sans-serif'
export const MONOSPACE_FONT = '"Courier New", Courier, monospace'

export const THEMES: readonly { id: ThemeId, label: string }[] = [
  { id: 'fo76-wasteland', label: 'Fallout 76 (amber)' },
  { id: 'text-chat', label: 'Text Chat' },
  { id: 'chevrons', label: 'Chevrons' },
  { id: 'shadows', label: 'Shadows' },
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

const SYSTEM_FONT_THEMES: ReadonlySet<ThemeId> = new Set(['fo76-wasteland', 'text-chat', 'chevrons', 'shadows'])
const BASE_FONT_SIZE = 14
const SCALE_MIN = 0.5
const SCALE_MAX = 2.5
const SCALE_UNSET_EPSILON = 0.005

function themeDefaultFont(themeId: ThemeId): string {
  return SYSTEM_FONT_THEMES.has(themeId) ? SYSTEM_FONT : MONOSPACE_FONT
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
