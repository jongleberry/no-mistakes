import { test as base } from '@playwright/test'

export const test = base.extend({ baseURL: 'https://example.org/cart/' })
export const dynamic = base.extend({ baseURL: process.env.SITE })
export const photo = { baseURL: 'https://example.org/photo/' }
export const cart = { baseURL: 'https://example.org/cart/' }
export function makeTest() { return base.extend({}) }
