import { test } from '@playwright/test'
import { deleted } from '../options'

test.use(process.env.CI ? deleted : { baseURL: 'https://example.org/photo/' })
test('deleted', async ({ page }) => page.goto('tools'))
