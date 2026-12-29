import { test } from '@playwright/test'
import '../write'
import { photo } from '../options'

test.use(photo)
test('photo', async ({ page }) => page.goto('tools'))
