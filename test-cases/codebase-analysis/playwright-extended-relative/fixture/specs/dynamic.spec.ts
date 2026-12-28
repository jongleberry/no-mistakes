import { dynamic as visit } from '../fixtures'

visit('dynamic', async ({ page }) => page.goto('tools'))
