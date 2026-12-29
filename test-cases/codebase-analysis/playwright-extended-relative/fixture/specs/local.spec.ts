import { mergeTests as combine } from '@playwright/test'
import { chain, empty } from '../fixtures'

const test = combine(chain, empty)
test('local merge', async ({ page }) => page.goto('tools'))
