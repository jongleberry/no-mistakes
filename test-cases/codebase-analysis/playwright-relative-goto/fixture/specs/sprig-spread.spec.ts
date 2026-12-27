import { test } from '@playwright/test'
import orchard from '../apricot'
const options = { baseURL: 'https://example.org/basket/' }
const alias = orchard
alias.use({ ...options })
test('sprig', async ({ page }) => page.goto('42'))
