import { unsafeMerge as visit } from '../fixtures'

visit('unsafeMerge', async ({ page }) => page.goto('tools'))
