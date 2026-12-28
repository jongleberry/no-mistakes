import { test } from '@playwright/test'
import { extended } from '../fixtures'
import { options } from '../writer'

extended.use(options)
test('tools', async ({ page }) => page.goto('tools'))
