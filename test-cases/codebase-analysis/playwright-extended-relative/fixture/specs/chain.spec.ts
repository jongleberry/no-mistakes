import { chain as visit } from '../fixtures'

visit('chain', async ({ page }) => page.goto('tools'))
