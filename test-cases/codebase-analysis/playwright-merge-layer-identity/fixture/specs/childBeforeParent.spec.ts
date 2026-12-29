import { childBeforeParent as visit } from '../fixtures'

visit('child before parent', async ({ page }) => page.goto('tools'))
