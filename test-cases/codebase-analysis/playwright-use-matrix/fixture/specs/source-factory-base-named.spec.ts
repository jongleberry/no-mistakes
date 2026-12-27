import { test } from '@playwright/test'
import { namedTest } from '../fixtures'
import { makeBase } from '../support'
namedTest.use(makeBase())

test('tools', async ({ page }) => page.goto('tools'))
