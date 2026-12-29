import { user as visit } from '../fixtures'

visit.afterEach(async ({ page }) => page.goto('tools'))
