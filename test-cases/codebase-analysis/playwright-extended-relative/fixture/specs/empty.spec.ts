import { empty as visit } from '../fixtures'

visit('empty', async ({ page }) => page.goto('tools'))
