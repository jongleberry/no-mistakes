import { test } from '@playwright/test'
import { different, same } from '../options'

test.use({ ...{ ...(process.env.CI && same) } || different })
test('object fallback', async ({ page }) => page.goto('tools'))
