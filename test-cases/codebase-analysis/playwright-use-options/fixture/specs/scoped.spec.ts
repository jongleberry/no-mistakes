import { test } from '@playwright/test'
import { getOptions } from '../support'

test.describe('scoped', () => {
  const scopedTest = test.extend({})
  scopedTest.use(getOptions())
  scopedTest('tools', async ({ page }) => page.goto('tools'))
})
