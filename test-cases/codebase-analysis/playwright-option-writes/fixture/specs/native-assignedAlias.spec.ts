import { test } from '@playwright/test'
import { assignedAlias as options } from '../options'

test.use(options)
test('tools', async ({ page }) => page.goto('tools'))
