import { test } from '@playwright/test'
import '../write'
import { replaced } from '../options'

replaced.baseURL = 'https://example.org/home/'
test.use(replaced)
test.use({ baseURL: 'https://example.org/checkout/' })
test('replaced', async ({ page }) => page.goto('tools'))
