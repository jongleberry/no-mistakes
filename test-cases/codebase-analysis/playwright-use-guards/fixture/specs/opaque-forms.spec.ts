import { test } from '@playwright/test'
import { cartTest } from '../merged'
import { handlers, importedCall, importedOptions } from '../support'

const local = () => handlers.users()
cartTest.use(local())
cartTest.use(importedCall())
cartTest.use(handlers.users())
cartTest.use(handlers.options)
cartTest.use({ ...importedOptions })
cartTest.use(process.env.CI ? local() : {})
cartTest.use(process.env.CI && local())
cartTest.use(local() || {})
test('tools', async ({ page }) => page.goto('tools'))
