import { test } from '@playwright/test'
import { suite } from 'custom-test-runner'
import { options } from '../options'

suite.describe('account', () => {
  suite.use(options)
  test('sign in', async ({ page }) => page.goto('https://accounts.example.org/login'))
})

test('tools', async ({ page }) => page.goto('tools'))
