import { test } from '@playwright/test'
import { cartTest } from '../fixtures'
import { handlers } from '../support'

const getOptions = () => handlers.users()
const options = getOptions()
cartTest.use(options)
test('tools', async ({ page }) => page.goto('tools'))
