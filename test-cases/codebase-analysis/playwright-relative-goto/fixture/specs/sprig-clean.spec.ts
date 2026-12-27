import { test } from '@playwright/test'
import orchard from '../apricot'
const options = { locale: 'fr' }
orchard.use(options)
test('sprig', async ({ page }) => page.goto('tools'))
