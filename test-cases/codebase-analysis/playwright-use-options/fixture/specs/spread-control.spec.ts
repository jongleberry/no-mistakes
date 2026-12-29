import { test } from '@playwright/test'
import { getCart } from '../support'
test.use({ ...getCart() })

test('tools', async ({ page }) => page.goto('tools'))
