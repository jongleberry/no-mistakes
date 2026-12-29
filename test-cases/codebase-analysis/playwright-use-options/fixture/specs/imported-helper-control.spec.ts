import { test } from '@playwright/test'
import { control } from '../h'
test.use(control)

test('tools', async ({ page }) => page.goto('tools'))
