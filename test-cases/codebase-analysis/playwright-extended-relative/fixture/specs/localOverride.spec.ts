import { test } from '@playwright/test'

const local = test.extend({ baseURL: 'https://example.org/photo/' })
local.use({ baseURL: 'https://example.org/cart/' })

local('local override', async ({ page }) => page.goto('tools'))
