import { test as base } from '@playwright/test'

export const test = base.extend({ baseURL: 'https://example.org/cart/' })
export { test as cartTest }
