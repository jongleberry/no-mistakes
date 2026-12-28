import { test } from '@playwright/test'
import { namedTest } from '../fixtures'
import { storageOptions } from '../support'
namedTest.use({ ...storageOptions })

test('tools', async ({ page }) => page.goto('tools'))
