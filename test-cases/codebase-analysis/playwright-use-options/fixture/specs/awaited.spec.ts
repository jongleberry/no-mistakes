import { test } from '@playwright/test'
import { namedTest } from '../fixtures'
import { asyncOptions } from '../support'
namedTest.use(await asyncOptions())

test('tools', async ({ page }) => page.goto('tools'))
