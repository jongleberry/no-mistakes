import { test } from '@playwright/test'
import { custom, returned } from '../built'
import { makeOptions } from '../support'

custom.use(makeOptions())
returned.use(makeOptions())
test('tools', async ({ page }) => page.goto('tools'))
