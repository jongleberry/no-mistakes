import { test } from '@playwright/test'
import { namedTest } from '../fixtures'
const options = { locale: 'fr' }
namedTest.use(options)

test('tools', async ({ page }) => page.goto('tools'))
