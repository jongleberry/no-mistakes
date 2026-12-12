import { expect, test } from 'vitest'
import { Standby } from '../src/idle'

test('loads the lamp on construction', async () => {
  const { status } = await new Standby().ready
  expect(status).toBe('ready')
})
