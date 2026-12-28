import { test } from '@playwright/test'
import { namedTest } from '../fixtures'
namedTest.use(JSON.parse('{}'))

test('tools', async ({ page }) => page.goto('tools'))
