import { custom, user } from '../fixtures'

custom('replacement', async ({ page }) => page.goto('tools'))
user('original', async ({ page }) => page.goto('tools'))
