import { test } from '@playwright/test'
import { photo } from '../options'

test.use(photo)
test('isolated', async ({ page }) => page.goto('tools'))
