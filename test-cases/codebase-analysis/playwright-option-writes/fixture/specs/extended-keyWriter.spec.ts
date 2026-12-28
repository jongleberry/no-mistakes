import { test } from '@playwright/test'
import { extended } from '../fixtures'
import { options } from '../key-writer'

extended.use(options)
test('tools', async ({ page }) => page.goto('tools'))
