import { accent } from './named.json'
import settings from './theme.json'

export function getTheme() {
  return settings.theme
}

export function getAccent() { return accent }
