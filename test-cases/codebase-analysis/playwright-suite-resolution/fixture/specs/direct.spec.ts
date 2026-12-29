import { makeTest } from '../fixtures'

const test = makeTest()
test('direct', async ({ page }) => page.goto('tools'))
