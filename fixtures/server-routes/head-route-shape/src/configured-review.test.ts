import { test } from 'vitest'
import { checkReview } from './configured-review'
test('configured review head', () => {
  checkReview('one')
})
