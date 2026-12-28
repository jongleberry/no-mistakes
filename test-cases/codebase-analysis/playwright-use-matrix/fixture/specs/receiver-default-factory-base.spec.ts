import { test } from '@playwright/test'
import defaultTest from '../fixtures'
import { makeBase } from '../support'
defaultTest.use(makeBase())

test('tools', async ({ page }) => page.goto('tools'))
