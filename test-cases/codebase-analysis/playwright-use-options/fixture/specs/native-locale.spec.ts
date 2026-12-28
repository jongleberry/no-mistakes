import { test } from '@playwright/test'
import { getLocale } from '../support'
test.use(await getLocale())

test('tools', async ({ page }) => page.goto('tools'))
