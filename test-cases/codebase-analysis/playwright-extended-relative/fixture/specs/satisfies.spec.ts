import { test as visit } from '@playwright/test'

visit.use({ baseURL: 'https://example.org/cart/' } satisfies { baseURL: string })
visit('satisfies', async ({ page }) => page.goto('tools'))
