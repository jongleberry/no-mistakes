import { parentBeforeChild as visit } from '../fixtures'

visit('parent before child', async ({ page }) => page.goto('tools'))
