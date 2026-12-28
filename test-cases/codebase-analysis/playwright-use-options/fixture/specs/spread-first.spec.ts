import { test } from '@playwright/test'
import { dynamic, getCart } from '../support'
test.use({ ...dynamic, ...getCart() })

test('tools', async ({ page }) => page.goto('tools'))
