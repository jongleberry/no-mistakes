import { custom as visit } from '../fixtures'

visit('custom', async ({ page }) => page.goto('tools'))
