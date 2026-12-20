import { TARGETS } from './callback-cast.mjs'

TARGETS.forEach(row => {
  ;(row.table satisfies string) = 'delta_rows'
})
