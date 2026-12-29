import { test } from '@playwright/test'
import { options } from '../h'
test.use(options)

test('tools', async ({ page }) => page.goto('tools'))
