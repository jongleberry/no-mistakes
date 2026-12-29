import { test } from '@playwright/test'
import { cartOptions, photoOptions } from '../options'

const options = [cartOptions, photoOptions]
const choice = process.env.CART ? cartOptions : photoOptions
test.use(process.env.CUSTOM ? options[0] : process.env.REPLACE ? { page: async () => {} } : choice)
test('mixed', async ({ page }) => page.goto('tools'))
