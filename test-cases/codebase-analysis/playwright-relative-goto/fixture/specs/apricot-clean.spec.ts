import { test } from '@playwright/test'
import orchard from '../apricot'
orchard.use({ locale: 'fr' })
test('apricot', async ({ page }) => page.goto('tools'))
