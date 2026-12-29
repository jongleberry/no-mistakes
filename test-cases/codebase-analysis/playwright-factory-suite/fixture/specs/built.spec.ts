import { test } from '@playwright/test'
import { built, suite } from '../built'

suite.use(built)
test('tools', async ({ page }) => page.goto('tools'))
