import { test } from '@playwright/test'
import { namedTest } from '../fixtures'
import { makeLocale } from '../support'
const options = makeLocale()
options.baseURL = 'https://example.org/cart/'
namedTest.use(options)

test('tools', async ({ page }) => page.goto('tools'))
