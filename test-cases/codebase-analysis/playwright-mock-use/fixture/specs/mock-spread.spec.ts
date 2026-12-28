import { test } from '@playwright/test'
import { handlers, mockApi } from '../support'

mockApi.use({ ...handlers.users() })
test('tools', async ({ page }) => page.goto('tools'))
