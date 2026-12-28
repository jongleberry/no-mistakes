import { test } from '@playwright/test'
import { importedCall, mockApi } from '../support'

mockApi.use(importedCall())
test('tools', async ({ page }) => page.goto('tools'))
