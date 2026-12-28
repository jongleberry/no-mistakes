import * as pw from '@playwright/test'
import { getOptions } from '../support'
pw.test.use(getOptions())

pw.test('tools', async ({ page }) => page.goto('tools'))
