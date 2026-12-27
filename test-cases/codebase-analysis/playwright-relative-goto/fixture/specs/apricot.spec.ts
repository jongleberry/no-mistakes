import { test } from '@playwright/test'
import orchard from '../apricot'
orchard.use({ baseURL: 'https://example.org/basket/' })
test('apricot', async ({ page }) => page.goto('42'))
