import { test } from '@playwright/test'
import '../write'
import { conditional } from '../options'

if (process.env.SITE) conditional.baseURL = 'https://example.org/home/'
test.use(conditional)
test('conditional', async ({ page }) => page.goto('tools'))
