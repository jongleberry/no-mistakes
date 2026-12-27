import { test } from '@playwright/test'
import { server } from '../mocks/server'
import { handler } from '../mocks/handlers'

server.use(handler)
test('preview', async ({ page }) => page.goto('tools'))
