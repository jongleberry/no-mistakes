import { test } from '@playwright/test'
import { namedTest } from '../fixtures'
import { getOptions, getLocale, harmless, middleware } from '../support'
function setup(o) { middleware.use(o) }
setup(getOptions())
namedTest.use(undefined)
namedTest.use(null)
namedTest.use(harmless)
namedTest.use(await getLocale())

test('tools', async ({ page }) => page.goto('tools'))
