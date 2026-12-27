import { test } from '@playwright/test'
import { suite } from 'custom-test-runner'
import { options } from '../options'

suite.use(options)
test('tools', async ({ page }) => page.goto('tools'))
