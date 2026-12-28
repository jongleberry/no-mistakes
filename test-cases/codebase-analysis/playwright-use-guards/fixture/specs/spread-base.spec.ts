import { test } from '@playwright/test'
import { cartTest } from '../fixtures'
import { locale, makeOptions } from '../support'

const shared = { ...locale(), ...makeOptions() }
cartTest.use({ ...shared, ...locale() })
test('tools', async ({ page }) => page.goto('tools'))
