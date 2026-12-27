import { test } from '@playwright/test'
import { makeOptions, mockApi } from '../support'

mockApi.use(makeOptions())
test('tools', async ({ page }) => page.goto('tools'))
