import { makeOptions, configurable, createReceiver } from './support'

export const built = makeOptions()
export const custom = configurable('cart')
export { test as suite } from '@playwright/test'
export const returned = createReceiver()
