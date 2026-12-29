import { mergeTests, test as base } from '@playwright/test'

const parent = base.extend({ baseURL: 'https://example.org/parent/' })
const child = parent.extend({ baseURL: 'https://example.org/photo/' })
export const layered = mergeTests(child, parent)
