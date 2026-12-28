import { test } from '@playwright/test'
import defaultTest from '../fixtures'
import { makeLocale } from '../support'
defaultTest.use(makeLocale())

test('tools', async ({ page }) => page.goto('tools'))
