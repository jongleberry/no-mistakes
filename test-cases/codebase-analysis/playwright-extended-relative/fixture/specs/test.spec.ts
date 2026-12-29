import { test as visit } from '../fixtures'

visit('test', async ({ page }) => page.goto('tools'))
