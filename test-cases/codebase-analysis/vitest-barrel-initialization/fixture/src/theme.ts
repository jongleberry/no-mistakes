import { accent } from './named.json'
import type { shade as PaletteShade } from './palette.json'
import { type shade as InlineShade, default as palette } from './palette.json'
import settings from './theme.json'

export function getTheme() {
  return settings.theme
}

export function getPalette(): PaletteShade | InlineShade {
  return palette.shade
}

export function getAccent() { return accent }
