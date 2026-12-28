import { test } from '@playwright/test'
import { cartTest } from '../fixtures'
import { handlers } from '../support'

const getOptions = () => handlers.users()
cartTest.use(getOptions())
test('tools', async ({ page }) => page.goto('tools'))
