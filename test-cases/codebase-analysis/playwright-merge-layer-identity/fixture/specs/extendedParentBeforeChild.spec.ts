import { extendedParentBeforeChild as visit } from '../fixtures'

visit('extended parent before child', async ({ page }) => page.goto('tools'))
