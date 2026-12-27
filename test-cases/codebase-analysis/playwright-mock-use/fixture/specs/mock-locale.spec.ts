import { test } from '@playwright/test'
import { locale, mockApi } from '../support'

mockApi.use(locale())
test('tools', async ({ page }) => page.goto('tools'))
