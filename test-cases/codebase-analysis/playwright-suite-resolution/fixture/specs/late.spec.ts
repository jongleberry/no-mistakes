import { dynamic as test } from '../fixtures'

test('late', async ({ page }) => page.goto('tools'))
test.use({ baseURL: 'https://example.org/cart/' })
