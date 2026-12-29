import { layered } from '../layers'

const options = process.env.CART ? { baseURL: 'https://example.org/cart/' } : {}
layered.use({ ...options })
layered('layered', async ({ page }) => page.goto('tools'))
