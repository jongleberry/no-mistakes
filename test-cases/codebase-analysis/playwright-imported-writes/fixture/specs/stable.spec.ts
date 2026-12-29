import { test } from '@playwright/test'
import '../write'
import { stable } from '../options'

test.use(stable)
test('stable', async ({ page }) => page.goto('tools'))
