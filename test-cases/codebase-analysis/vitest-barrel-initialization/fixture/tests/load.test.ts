import { expect, test } from 'vitest'
import { load } from '../src/request'

test('invokes the returned loader', async () => {
  expect((await load()).status).toBe('ready')
})
