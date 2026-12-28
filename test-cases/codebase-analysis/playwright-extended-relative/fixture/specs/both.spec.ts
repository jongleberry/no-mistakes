import { cart, user } from '../fixtures'

cart.use({ baseURL: 'https://example.org/photo/' })
cart('suite wins', async ({ page }) => page.goto('tools'))
user('same suite', async ({ page }) => page.goto('tools'))
