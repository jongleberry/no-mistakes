import { dynamic as visit } from '../fixtures'

visit.use({ baseURL: 'https://example.org/cart/' })

visit('dynamic override', async ({ page }) => page.goto('tools'))
