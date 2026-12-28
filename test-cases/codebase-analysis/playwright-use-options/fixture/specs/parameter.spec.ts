import { test } from '@playwright/test'
import { namedTest } from '../fixtures'
import { getOptions } from '../support'
function setup(o) { namedTest.use(o) }
setup(getOptions())

test('tools', async ({ page }) => page.goto('tools'))
