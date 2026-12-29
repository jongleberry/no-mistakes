import { test } from '@playwright/test'
import { derived, settings } from '../support'

const cart = derived()
cart.use(settings)
test('tools', async ({ page }) => page.goto('tools'))
