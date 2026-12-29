import { remotePageTest as test } from '../fixtures'

test('remotePage', async ({ page }) => page.goto('tools'))
