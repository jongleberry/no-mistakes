import { test } from '@playwright/test'
import { createMiddleware, makeOptions } from '../support'
import { changed } from '../changed'

const reassigned = changed()
reassigned.use({ page: {} })
const cartTest = createMiddleware()
cartTest.use(makeOptions())
test('tools', async ({ page }) => page.goto('tools'))
