import { expect, test } from 'vitest'
import './helper'
import { shade } from './reader'

test('mixes mint into blush', async () => {
  expect(await shade()).toBe('mint')
})
