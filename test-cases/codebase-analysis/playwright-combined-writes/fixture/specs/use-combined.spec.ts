import { test } from '@playwright/test'
import '../write'
import { combined } from '../options'

combined.baseURL = 'https://example.org/home/'
test.use(combined)
test('combined', async ({ page }) => page.goto('tools'))
