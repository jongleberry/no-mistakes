import { test } from '@playwright/test'
const same = { baseURL: 'https://example.org/photo/' }
const peer = { baseURL: 'https://example.org/photo/' }

const flag = process.env.CI
test.use({ ...((flag && same) || peer), baseURL: 'https://example.org/photo/' })
test('local-or-same-before', async ({ page }) => page.goto('tools'))
