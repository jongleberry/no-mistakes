import { inlineMerge as visit } from '../fixtures'

visit('inlineMerge', async ({ page }) => page.goto('tools'))
