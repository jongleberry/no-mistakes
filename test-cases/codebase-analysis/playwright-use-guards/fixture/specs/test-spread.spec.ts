import { test } from '@playwright/test'
import { cartTest } from '../fixtures'
import { handlers } from '../support'

cartTest.use({ ...handlers.users() })
test('tools', async ({ page }) => page.goto('tools'))
