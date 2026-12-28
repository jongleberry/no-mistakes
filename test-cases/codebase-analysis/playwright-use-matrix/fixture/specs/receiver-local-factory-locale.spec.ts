import { test } from '@playwright/test'
import { namedTest } from '../fixtures'
const localTest = namedTest.extend({})
import { makeLocale } from '../support'
localTest.use(makeLocale())

test('tools', async ({ page }) => page.goto('tools'))
