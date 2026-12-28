import { makeOptions, configurable } from './support'

export const built = makeOptions()
export const custom = configurable('cart')
export { test as suite } from '@playwright/test'
