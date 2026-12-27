import { test } from '@playwright/test'
import { handlers, mockApi } from '../support'

const getOptions = () => handlers.users()
mockApi.use(getOptions())
test('tools', async ({ page }) => page.goto('tools'))
