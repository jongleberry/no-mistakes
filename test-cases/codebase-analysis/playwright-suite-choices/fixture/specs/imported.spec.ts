import { test } from '@playwright/test'
import { cartOptions, photoOptions } from '../options'

test.use(process.env.CART ? cartOptions : photoOptions)
test('imported', async ({ page }) => page.goto('tools'))
