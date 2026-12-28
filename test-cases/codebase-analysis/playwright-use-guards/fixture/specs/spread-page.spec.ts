import { test } from '@playwright/test'
import { cartTest } from '../fixtures'
import { locale, pageFactory } from '../support'

cartTest.use({ ...locale(), ...pageFactory() })
test('tools', async ({ page }) => page.goto('tools'))
