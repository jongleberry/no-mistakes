import { test } from '@playwright/test'
import { namedTest } from '../fixtures'
import { localeOptions } from '../support'
namedTest.use({ ...localeOptions })

test('tools', async ({ page }) => page.goto('tools'))
