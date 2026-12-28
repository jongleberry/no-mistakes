import { test, devices } from '@playwright/test'
import { cartTest } from '../fixtures'
import { locale } from '../support'

const otherLocale = () => ({ locale: 'fr-FR' })
cartTest.use(process.env.CI ? locale() : {})
cartTest.use({ ...locale(), ...otherLocale() })
cartTest.use({ ...devices['Desktop Chrome'], ...locale() })
cartTest.use(process.env.CI && { colorScheme: 'dark' })
cartTest.use(locale() || {})
test('tools', async ({ page }) => page.goto('tools'))
