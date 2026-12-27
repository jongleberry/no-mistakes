import { test } from '@playwright/test'
import { namedTest } from '../fixtures'
const localTest = namedTest.extend({})
const key = 'locale'
localTest.use({ [key]: 'fr' })

test('tools', async ({ page }) => page.goto('tools'))
