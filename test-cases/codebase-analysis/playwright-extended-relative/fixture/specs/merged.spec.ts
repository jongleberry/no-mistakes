import { merged as visit } from '../fixtures'

visit('merged', async ({ page }) => page.goto('tools'))
