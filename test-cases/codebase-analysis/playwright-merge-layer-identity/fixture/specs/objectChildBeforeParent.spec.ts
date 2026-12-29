import { objectChildBeforeParent as visit } from '../fixtures'

visit('object child before parent', async ({ page }) => page.goto('tools'))
