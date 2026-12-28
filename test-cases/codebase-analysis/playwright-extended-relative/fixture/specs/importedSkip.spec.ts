import { user as visit } from '../fixtures'

visit.skip('imported skip', async ({ page }) => page.goto('tools'))
