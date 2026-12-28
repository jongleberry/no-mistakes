import { test } from '@playwright/test'
import { namedTest } from '../fixtures'
import { dynamic } from '../support'
namedTest.use(dynamic)

test('tools', async ({ page }) => page.goto('tools'))
