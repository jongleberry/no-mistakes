import { test } from '@playwright/test'
import { namedTest } from '../fixtures'
import { makeLocale } from '../support'
namedTest.use(makeLocale())

test('tools', async ({ page }) => page.goto('tools'))
