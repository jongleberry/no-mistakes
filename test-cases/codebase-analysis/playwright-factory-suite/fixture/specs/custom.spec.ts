import { test } from '@playwright/test'
import { custom } from '../built'
import { makeOptions } from '../support'

custom.use(makeOptions())
test('tools', async ({ page }) => page.goto('tools'))
