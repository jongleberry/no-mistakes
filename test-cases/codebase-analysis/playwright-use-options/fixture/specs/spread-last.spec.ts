import { test } from '@playwright/test'
import { dynamic, getCart } from '../support'
test.use({ ...getCart(), ...dynamic })

test('tools', async ({ page }) => page.goto('tools'))
