import { test } from '@playwright/test'
import { namedTest } from '../fixtures'
namedTest.use({ [process.env.KEY]: 'state.json' })

test('tools', async ({ page }) => page.goto('tools'))
