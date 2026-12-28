import { test } from '@playwright/test'
import { lookup as options } from '../options'

test.use(options[process.env.ENV!])
test('tools', async ({ page }) => page.goto('tools'))
