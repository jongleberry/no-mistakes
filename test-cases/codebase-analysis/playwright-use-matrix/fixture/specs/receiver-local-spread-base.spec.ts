import { test } from '@playwright/test'
import { namedTest } from '../fixtures'
const localTest = namedTest.extend({})
import { baseOptions } from '../support'
localTest.use({ ...baseOptions })

test('tools', async ({ page }) => page.goto('tools'))
