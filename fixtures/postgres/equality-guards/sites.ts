import { query } from '@example/db'

declare const id: number
declare function note(value: string): void

const T = [{ table: 'a_votes', col: 'a_id' }, { table: 'b_votes', col: 'b_id' }] as const
type VoteTable = 'a_votes' | 'b_votes' | 'zzz'
type NarrowVoteTable = 'a_votes' | 'zzz'

// #7805: a throwing inequality guard narrows an open key for the rest of the block.
export async function equalityGuard(voteTable: string) {
  if (voteTable !== 'a_votes' && voteTable !== 'b_votes') throw new RangeError(voteTable)
  await query(`SELECT old.id FROM ${voteTable} old WHERE old.id = $1
     ORDER BY old.id LIMIT 10 ${voteTable === 'a_votes' ? 'OFFSET 1' : ''}`, [id])
}

// #7805: a conditional-only template is decided per member, labeled by the key.
export async function conditionalOnlyTemplate(voteTable: string) {
  if (voteTable !== 'a_votes' && voteTable !== 'b_votes') throw new RangeError(voteTable)
  await query(`SELECT old.id FROM a_votes old WHERE old.id = $1
     ORDER BY old.id LIMIT 10 ${voteTable === 'a_votes' ? 'OFFSET 1' : ''}`, [id])
}

// #7805: a switch whose default throws narrows to its literal cases.
export async function switchGuard(voteTable: string) {
  switch (voteTable) {
    case 'a_votes':
    case 'b_votes':
      break
    default:
      throw new RangeError(voteTable)
  }
  await query(`SELECT old.id FROM ${voteTable} old WHERE old.id = $1
     ORDER BY old.id LIMIT 10 ${voteTable === 'a_votes' ? 'OFFSET 1' : ''}`, [id])
}

// Control: a reassigned key stays open.
export async function reassignedAfterGuard(rewrittenTable: string) {
  if (rewrittenTable !== 'a_votes' && rewrittenTable !== 'b_votes') throw new RangeError(rewrittenTable)
  rewrittenTable = 'b_votes'
  await query(`SELECT old.id FROM ${rewrittenTable} old WHERE old.id = $1
     ORDER BY old.id LIMIT 10 ${rewrittenTable === 'a_votes' ? 'OFFSET 1' : ''}`, [id])
}

// Control: a guard that does not exit narrows nothing.
export async function nonExitingGuard(voteTable: string) {
  if (voteTable !== 'a_votes') note(voteTable)
  await query(`SELECT old.id FROM ${voteTable} old WHERE old.id = $1
     ORDER BY old.id LIMIT 10 ${voteTable === 'a_votes' ? 'OFFSET 1' : ''}`, [id])
}

// Control: an inner parameter shadows the narrowed key.
export async function shadowedByParameter(voteTable: string) {
  if (voteTable !== 'a_votes' && voteTable !== 'b_votes') throw new RangeError(voteTable)
  const read = async (voteTable: string) =>
    query(`SELECT old.id FROM ${voteTable} old WHERE old.id = $1
       ORDER BY old.id LIMIT 10 ${voteTable === 'a_votes' ? 'OFFSET 1' : ''}`, [id])
  await read('zzz')
}

// Control: an inner const shadows the narrowed key.
export async function shadowedByConst(voteTable: string) {
  if (voteTable !== 'a_votes' && voteTable !== 'b_votes') throw new RangeError(voteTable)
  {
    const voteTable: 'c_votes' = 'c_votes'
    await query(`SELECT old.id FROM ${voteTable} old WHERE old.id = $1
       ORDER BY old.id LIMIT 10 ${voteTable === 'c_votes' ? 'OFFSET 1' : ''}`, [id])
  }
}

// Control: a guard in a nested block does not narrow a read outside it.
export async function nestedBlockGuard(voteTable: string, flag: boolean) {
  if (flag) {
    if (voteTable !== 'a_votes' && voteTable !== 'b_votes') throw new RangeError(voteTable)
  }
  await query(`SELECT old.id FROM ${voteTable} old WHERE old.id = $1
     ORDER BY old.id LIMIT 10 ${voteTable === 'a_votes' ? 'OFFSET 1' : ''}`, [id])
}

// Control: breaking out of a switch case does not narrow the read after the switch.
export async function switchBreakEscape(voteTable: string, flag: boolean) {
  switch (flag) {
    case true:
      if (voteTable !== 'a_votes' && voteTable !== 'b_votes') break
      note(voteTable)
  }
  await query(`SELECT old.id FROM ${voteTable} old WHERE old.id = $1
     ORDER BY old.id LIMIT 10 ${voteTable === 'a_votes' ? 'OFFSET 1' : ''}`, [id])
}

// Control: more than 64 guard literals are not enumerated.
export async function wideGuard(wideTable: string) {
  if (wideTable !== 'a_votes' && wideTable !== 'b_votes' && wideTable !== 'v00' && wideTable !== 'v01' && wideTable !== 'v02' && wideTable !== 'v03' && wideTable !== 'v04' && wideTable !== 'v05' && wideTable !== 'v06' && wideTable !== 'v07' && wideTable !== 'v08' && wideTable !== 'v09' && wideTable !== 'v10' && wideTable !== 'v11' && wideTable !== 'v12' && wideTable !== 'v13' && wideTable !== 'v14' && wideTable !== 'v15' && wideTable !== 'v16' && wideTable !== 'v17' && wideTable !== 'v18' && wideTable !== 'v19' && wideTable !== 'v20' && wideTable !== 'v21' && wideTable !== 'v22' && wideTable !== 'v23' && wideTable !== 'v24' && wideTable !== 'v25' && wideTable !== 'v26' && wideTable !== 'v27' && wideTable !== 'v28' && wideTable !== 'v29' && wideTable !== 'v30' && wideTable !== 'v31' && wideTable !== 'v32' && wideTable !== 'v33' && wideTable !== 'v34' && wideTable !== 'v35' && wideTable !== 'v36' && wideTable !== 'v37' && wideTable !== 'v38' && wideTable !== 'v39' && wideTable !== 'v40' && wideTable !== 'v41' && wideTable !== 'v42' && wideTable !== 'v43' && wideTable !== 'v44' && wideTable !== 'v45' && wideTable !== 'v46' && wideTable !== 'v47' && wideTable !== 'v48' && wideTable !== 'v49' && wideTable !== 'v50' && wideTable !== 'v51' && wideTable !== 'v52' && wideTable !== 'v53' && wideTable !== 'v54' && wideTable !== 'v55' && wideTable !== 'v56' && wideTable !== 'v57' && wideTable !== 'v58' && wideTable !== 'v59' && wideTable !== 'v60' && wideTable !== 'v61' && wideTable !== 'v62') throw new RangeError(wideTable)
  await query(`SELECT old.id FROM ${wideTable} old WHERE old.id = $1
     ORDER BY old.id LIMIT 10 ${wideTable === 'a_votes' ? 'OFFSET 1' : ''}`, [id])
}

// The guarded-find alias this work builds on: the open key follows the found row.
export async function findOpenKey(voteTable: string) {
  const config = T.find(c => c.table === voteTable)
  if (!config) throw new RangeError(voteTable)
  await query(`SELECT old.id FROM ${config.table} old WHERE old.id = $1
     ORDER BY old.id LIMIT 10 ${voteTable === 'a_votes' ? 'OFFSET 1' : ''}`, [id])
}

// #7806: the union key is filtered through the found row and stays paired with it.
export async function findUnionKey(voteTable: VoteTable) {
  const config = T.find(c => c.table === voteTable)
  if (!config) throw new RangeError(voteTable)
  await query(`SELECT old.${config.col} FROM ${config.table} old
     JOIN ${voteTable} keyed ON keyed.id = old.id`)
  await query(`SELECT old.id FROM ${config.table} old WHERE old.id = $1
     ORDER BY old.id LIMIT 10 ${voteTable === 'zzz' ? 'OFFSET 1' : ''}`, [id])
}

// #7806: declared values outside the row set also remove impossible rows.
export async function findUnionSubset(voteTable: NarrowVoteTable) {
  const config = T.find(c => c.table === voteTable)
  if (!config) throw new RangeError(voteTable)
  await query(`SELECT old.${config.col} FROM ${config.table} old
     JOIN ${voteTable} keyed ON keyed.id = old.id`)
}

// Control: a find guard in a nested block leaves the declared union in place outside it.
export async function findUnionNested(voteTable: VoteTable, flag: boolean) {
  if (flag) {
    const config = T.find(c => c.table === voteTable)
    if (!config) throw new RangeError(voteTable)
  }
  await query(`SELECT old.id FROM ${voteTable} old WHERE old.id = $1
     ORDER BY old.id LIMIT 10 ${voteTable === 'zzz' ? 'OFFSET 1' : ''}`, [id])
}

// Control: a reassigned union key keeps its declared domain and no row pairing.
export async function findUnionReassigned(unionRewrite: VoteTable) {
  const config = T.find(c => c.table === unionRewrite)
  if (!config) throw new RangeError(unionRewrite)
  unionRewrite = 'zzz'
  await query(`SELECT old.id FROM ${config.table} old WHERE old.id = $1
     ORDER BY old.id LIMIT 10 ${unionRewrite === 'zzz' ? 'OFFSET 1' : ''}`, [id])
}

// #7805: a union-typed key intersects the guard literals with its declared domain.
export async function unionGuardIntersection(voteTable: NarrowVoteTable) {
  if (voteTable !== 'a_votes' && voteTable !== 'b_votes') throw new RangeError(voteTable)
  await query(`SELECT old.id FROM a_votes old WHERE old.id = $1
     ORDER BY old.id LIMIT 10 ${voteTable === 'zzz' ? 'OFFSET 1' : ''}`, [id])
}

// Successive exits narrow the same key to their intersection, so OFFSET runs for a_votes.
export async function successiveKeyGuards(voteTable: string) {
  if (voteTable !== 'a_votes' && voteTable !== 'b_votes') throw new RangeError(voteTable)
  if (voteTable !== 'a_votes') throw new RangeError(voteTable)
  await query(`SELECT old.id FROM ${voteTable} old WHERE old.id = $1
     ORDER BY old.id LIMIT 10 ${voteTable === 'a_votes' ? 'OFFSET 1' : ''}`, [id])
}

// Control: a switch default that does not exit narrows nothing.
export async function switchDefaultBreak(voteTable: string) {
  switch (voteTable) {
    case 'a_votes':
    case 'b_votes':
      break
    default:
      break
  }
  await query(`SELECT old.id FROM ${voteTable} old WHERE old.id = $1
     ORDER BY old.id LIMIT 10 ${voteTable === 'a_votes' ? 'OFFSET 1' : ''}`, [id])
}

export async function suppressedConditional(voteTable: string) {
  if (voteTable !== 'a_votes' && voteTable !== 'b_votes') throw new RangeError(voteTable)
  await query(`SELECT old.id FROM a_votes old WHERE old.id = $1
     ORDER BY old.id LIMIT 10 ${voteTable === 'a_votes' ? 'OFFSET 1' : ''}`, [id]) // no-mistakes-disable-line postgres-no-offset
}

export async function splitConditional(voteTable: string) {
  if (voteTable !== 'a_votes' && voteTable !== 'b_votes') throw new RangeError(voteTable)
  await query(`SELECT old.id FROM a_votes old WHERE old.id = $1
     ORDER BY old.id LIMIT 10 ${voteTable === 'a_votes'
       ? 'OFFSET 1'
       : 'OFFSET 2'}`, [id])
}
