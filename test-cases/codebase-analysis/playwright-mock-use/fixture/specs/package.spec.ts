import { test } from '@playwright/test'
import { handlers } from '../support'
import { api } from 'mock-package'

api.use(handlers.users())
test('tools', async ({ page }) => page.goto('tools'))
