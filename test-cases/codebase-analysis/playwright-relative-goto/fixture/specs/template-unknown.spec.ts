import { test } from '@playwright/test'
test('photo', async ({ page }) => page.goto(`./${process.env.PHOTO_ID}`))
