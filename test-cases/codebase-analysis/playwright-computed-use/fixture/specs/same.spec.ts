import { test } from '@playwright/test'
import { cartTest } from '../fixtures'

const getOptions = () => ({ baseURL: 'https://example.org/photo/' })
cartTest.use({ ...getOptions() })
test('tools', async ({ page }) => page.goto('tools'))
