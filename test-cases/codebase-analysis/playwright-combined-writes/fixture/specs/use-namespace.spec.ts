import { test } from '@playwright/test'
import '../write'
import { photo } from '../options'

test.use(photo)
test('namespace', async ({ page }) => page.goto('tools'))
