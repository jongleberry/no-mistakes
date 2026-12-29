import { custom as visit } from '../fixtures'

visit('root', async ({ page }) => page.goto('/photo/tools'))
