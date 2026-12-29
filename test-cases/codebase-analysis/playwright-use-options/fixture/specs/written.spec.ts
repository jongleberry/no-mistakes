import { test } from '@playwright/test'
import { namedTest } from '../fixtures'
import { options } from '../support'
namedTest.use(options)

test('tools', async ({ page }) => page.goto('tools'))
