import { test } from '@playwright/test'
import { namedTest } from '../fixtures'
import { getOptions } from '../support'
namedTest.use(getOptions())

test('tools', async ({ page }) => page.goto('tools'))
