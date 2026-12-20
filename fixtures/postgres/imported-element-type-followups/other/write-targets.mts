import { WRITTEN_TARGETS } from '../shared/written-targets.mjs'
const row = WRITTEN_TARGETS.find(entry => entry.table === 'alpha_rows')
if (row) row.table = 'delta_rows'
