import { test } from '@playwright/test'
import { cartTest } from '../fixtures'

const key = 'locale'
const getOptions = () => ({ [key]: 'fr' })
cartTest.use(getOptions())
test('tools', async ({ page }) => page.goto('tools'))
