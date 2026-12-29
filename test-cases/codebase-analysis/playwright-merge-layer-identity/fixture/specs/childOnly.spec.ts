import { childCart as visit } from '../fixtures'

visit('child only', async ({ page }) => page.goto('tools'))
