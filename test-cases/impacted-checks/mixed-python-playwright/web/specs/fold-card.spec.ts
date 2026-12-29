import { expect, test } from '@playwright/test'
import { stackHeight } from './stack'

test('two folds make four layers of card', () => {
  expect(stackHeight(2)).toBe(12)
})
