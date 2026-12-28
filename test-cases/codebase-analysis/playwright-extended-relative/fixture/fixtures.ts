import { mergeTests, test as base } from '@playwright/test'
import * as pw from '@playwright/test'
import { replacement } from './fixture-parts'

export { test } from '@playwright/test'
export const empty = base.extend({})
export const user = base.extend<{ user: string }>({
  user: async ({}, use) => { await use('a') },
})
export const chain = user.extend({})
export const merged = mergeTests(empty, user)
export const custom = base.extend({
  page: async ({ page }, use) => { await use(page) },
})
export const contextTest = base.extend({
  context: async ({ context }, use) => { await use(context) },
})
export const dynamic = base.extend({ baseURL: process.env.SITE })
export const unsafeMerge = mergeTests(empty, custom)
export const cart = base.extend({ baseURL: 'https://example.org/cart/' }).extend({})
export const spreadReplacement = base.extend({
  ...replacement,
  baseURL: 'https://example.org/cart/',
})
export const namespaceBase = pw.test.extend({})
export const namespaceCustom = pw.test.extend({
  page: async ({ page }, use) => { await use(page) },
})
export const inlineMerge = mergeTests(base.extend({
  page: async ({ page }, use) => { await use(page) },
}), base)
function makeTest() { return base.extend({}) }
export const factoryMade = makeTest()
