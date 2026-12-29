import { user as visit } from '../fixtures'

visit('user', async ({ page }) => page.goto('tools'))
