import { test } from '@playwright/test'
import { different, same } from '../options'

test.use(process.env.CI ? { ...different, ...same } : { baseURL: 'https://example.org/photo/' })
test('nestedChoice', async ({ page }) => page.goto('tools'))
