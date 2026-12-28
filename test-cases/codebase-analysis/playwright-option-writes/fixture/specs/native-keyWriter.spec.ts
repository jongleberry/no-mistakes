import { test } from '@playwright/test'
import { options } from '../key-writer'

test.use(options)
test('tools', async ({ page }) => page.goto('tools'))
