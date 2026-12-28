import { test } from '@playwright/test'
import { photo, cart } from '../fixtures'

test.use({ ...photo, ...cart, ...photo })
test('spread', async ({ page }) => page.goto('tools'))
