import { contextTest as visit } from '../fixtures'

visit('contextTest', async ({ page }) => page.goto('tools'))
