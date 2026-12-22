import { write } from '@data-stores/psql'
const providers = [{name:'github',table:'github_accounts'},{name:'linkedin',table:'linkedin_accounts'},{name:'x',table:'x_accounts'}] as const
export async function insert(name:string) {
  const p = providers.find(candidate => candidate.name === name)
  if (!p) throw new Error()
  await write(`INSERT INTO ${p.table} (${p.name === 'linkedin' ? '' : 'id, '} user_id) VALUES (${p.name === 'linkedin' ? ''  : p.name === 'x' ? 'DEFAULT,' : 'uuidv7(),'} $1)`, [1])
}
