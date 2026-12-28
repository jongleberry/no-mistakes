import { devices as presets } from '@playwright/test'
export const baseOptions = { baseURL: 'https://example.org/cart/' }
export const localeOptions = { locale: 'fr' }
export const storageOptions = { storageState: 'state.json' }
export const makeBase = () => ({ baseURL: 'https://example.org/cart/' })
export const makeLocale = () => ({ locale: 'fr' })
export const makeStorage = () => ({ storageState: 'state.json' })
export function getNull() { return null }
export const getFalse = () => false
const key = 'locale'
export function shadow(key) { return { [key]: 'https://example.org/cart/' } }
export const shadowArrow = (key) => ({ [key]: 'https://example.org/cart/' })
export const desktop = () => ({
  ...presets['Desktop Chrome'],
  viewport: { width: 1280, height: 720 },
  storageState: 'state.json',
  [key]: 'fr',
})
