import { mergeTests, test as base } from '@playwright/test'
import { cartTest as other } from './fixtures'

export const cartTest = mergeTests(base, other)
