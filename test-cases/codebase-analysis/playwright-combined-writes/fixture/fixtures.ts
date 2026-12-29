import { test as base } from '@playwright/test'
import './write'
import { conditional, combined, replaced, photo, stable } from './options'

if (process.env.SITE) conditional.baseURL = 'https://example.org/home/'
combined.baseURL = 'https://example.org/home/'
replaced.baseURL = 'https://example.org/home/'

export const conditionalTest = base.extend(conditional)
export const combinedTest = base.extend(combined)
export const replacedTest = base.extend(replaced).extend({ baseURL: 'https://example.org/checkout/' })
export const namespaceTest = base.extend(photo)
export const stableTest = base.extend(stable)
