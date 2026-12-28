import { test } from '@playwright/test'
import { namedTest } from '../fixtures'
import { getConfig } from '../support'
const { opts } = getConfig()
namedTest.use(opts)

test('tools', async ({ page }) => page.goto('tools'))
