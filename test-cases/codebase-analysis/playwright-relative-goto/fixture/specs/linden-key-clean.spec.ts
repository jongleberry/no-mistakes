import { test } from '@playwright/test'
import cartTest from '../apricot'
const key = 'locale'
cartTest.use({ [key]: 'fr' })
test('linden', async ({ page }) => page.goto('tools'))
