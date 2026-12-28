import { test } from '@playwright/test'
import { extended } from '../fixtures'
import { lookup as options } from '../options'

extended.use(options[process.env.ENV!])
test('tools', async ({ page }) => page.goto('tools'))
