import { tables, viaPath, clean } from '@local/data'
import { renamed, clean as untouched } from '@sample/store'
import { viaWorkspace } from '@sample/store/data'
const alias: { table: string } = tables[0]
alias.table = 'c_votes'
viaPath(tables[0].table)
renamed(tables[0].table)
viaWorkspace(tables[0].table)
clean(tables[1].table)
untouched(tables[1].table)
