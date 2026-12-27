import { test } from '@playwright/test'
import { suite } from 'custom-test-runner'
import { options } from '../options'
import { openTools } from '../navigation'

test.describe('basket', () => {
  suite.use(options)
  test('open tools', async ({ page }) => {
    await openTools(page)
  })
})
