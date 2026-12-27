import { test } from '@playwright/test'
const id = '42'
test('photo', async ({ page }) => page.goto(`./${id}`))
