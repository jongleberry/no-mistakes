import { test } from '@playwright/test'
import { namedTest } from '../fixtures'
import { baseOptions } from '../support'
namedTest.use({ ...baseOptions })

test('tools', async ({ page }) => page.goto('tools'))
