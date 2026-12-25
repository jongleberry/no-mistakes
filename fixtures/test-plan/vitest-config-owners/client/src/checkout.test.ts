import { http, HttpResponse } from 'msw'
import { setupServer } from 'msw/node'
import { expect, test } from 'vitest'
import { pay } from './checkout'

const server = setupServer(http.post('*/charges', () => HttpResponse.json({ state: 'paid' })))

test('charges the card', async () => {
  server.listen()
  expect(await pay(5)).toBe('paid')
  server.close()
})
