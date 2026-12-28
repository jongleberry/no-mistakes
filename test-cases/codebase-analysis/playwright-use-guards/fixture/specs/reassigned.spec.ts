import { test } from '@playwright/test'
import { cartTest } from '../fixtures'
import { locale, makeOptions } from '../support'

let options = makeOptions()
options = locale()
cartTest.use(options)
test('tools', async ({ page }) => page.goto('tools'))
