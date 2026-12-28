import { test } from '@playwright/test'
import { handlers, mockApi } from '../support'

const getOptions = () => handlers.users()
const options = getOptions()
mockApi.use(options)
test('tools', async ({ page }) => page.goto('tools'))
