import { mergeTests } from '@playwright/test'
import { createCartTest, parentPhoto } from '../fixtures'

const visit = createCartTest()
visit.use({ locale: 'en' })
visit('factory merge', async ({ page }) => page.goto('tools'))

const again = mergeTests(visit, parentPhoto)
again('shared parent again', async ({ page }) => page.goto('tools'))
