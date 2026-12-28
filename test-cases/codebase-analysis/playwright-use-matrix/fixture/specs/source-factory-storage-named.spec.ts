import { test } from '@playwright/test'
import { namedTest } from '../fixtures'
import { makeStorage } from '../support'
namedTest.use(makeStorage())

test('tools', async ({ page }) => page.goto('tools'))
