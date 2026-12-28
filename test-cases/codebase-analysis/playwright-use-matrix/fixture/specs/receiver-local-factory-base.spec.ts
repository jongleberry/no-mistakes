import { test } from '@playwright/test'
import { namedTest } from '../fixtures'
const localTest = namedTest.extend({})
import { makeBase } from '../support'
localTest.use(makeBase())

test('tools', async ({ page }) => page.goto('tools'))
