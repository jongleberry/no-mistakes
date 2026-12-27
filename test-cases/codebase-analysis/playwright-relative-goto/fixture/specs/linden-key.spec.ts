import { test } from '@playwright/test'
import cartTest from '../apricot'
const key = 'baseURL'
cartTest.use({ [key]: 'https://example.org/basket/' })
test('linden', async ({ page }) => page.goto('42'))
