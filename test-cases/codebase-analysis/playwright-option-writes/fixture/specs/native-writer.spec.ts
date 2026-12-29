import { test } from '@playwright/test'
import { options } from '../writer'

test.use(options)
test('tools', async ({ page }) => page.goto('tools'))
