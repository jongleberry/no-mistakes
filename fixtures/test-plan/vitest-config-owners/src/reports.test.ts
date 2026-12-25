import { expect, test } from 'vitest'
import { listReports } from './reports'

test('lists no reports in a new folder', () => {
  expect(listReports()).toEqual([])
})
