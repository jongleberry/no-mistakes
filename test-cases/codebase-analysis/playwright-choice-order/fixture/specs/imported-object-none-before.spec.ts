import { test } from '@playwright/test'
import { none, quiet } from '../options'

const flag = process.env.CI
test.use({ ...(flag ? none : quiet), baseURL: 'https://example.org/photo/' })
test('imported-object-none-before', async ({ page }) => page.goto('tools'))
