import { test } from '@playwright/test'
import { cartTest } from '../fixtures'

const getOptions = () => ({ locale: 'en' })
cartTest.use(getOptions())
test('tools', async ({ page }) => page.goto('tools'))
