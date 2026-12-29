import { test } from '@playwright/test'
import { different, same } from '../options'

test.use({ baseURL: 'https://example.org/photo/', ...(process.env.CI && { ...different, ...same }) })
test('nestedGuard', async ({ page }) => page.goto('tools'))
