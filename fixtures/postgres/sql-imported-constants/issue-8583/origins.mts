import { read } from 'db'
import { aliased as letters, reassigned, widened, spread, loaded } from './names.mts'
import { mutated } from './mutated.mts'
import { pushedElsewhere } from './pushed.mts'
import { forwarded } from './barrel.mts'
import { pushedThroughBarrel } from './pushed-barrel.mts'
import { starred } from './star.mts'
import { relayed } from './relay.mts'
import { looped } from './cycle-a.mts'
import { missing } from './missing.mts'
import * as space from './spaced.mts'
import defaulted from './defaulted.mts'
export const aliasedImport = () => read(`SELECT * FROM (${letters.map((t) => `SELECT id FROM ${t}`).join(' UNION ALL ')}) u`, [])
export const oneReExport = () => read(`SELECT * FROM (${forwarded.map((t) => `SELECT id FROM ${t}`).join(' UNION ALL ')}) u`, [])
export const letUnproven = () => read(`SELECT * FROM (${reassigned.map((t) => `SELECT id FROM ${t}`).join(' UNION ALL ')}) u`, [])
export const mutatedUnproven = () => read(`SELECT * FROM (${mutated.map((t) => `SELECT id FROM ${t}`).join(' UNION ALL ')}) u`, [])
export const widenedUnproven = () => read(`SELECT * FROM (${widened.map((t) => `SELECT id FROM ${t}`).join(' UNION ALL ')}) u`, [])
export const spreadUnproven = () => read(`SELECT * FROM (${spread.map((t) => `SELECT id FROM ${t}`).join(' UNION ALL ')}) u`, [])
export const loadedUnproven = () => read(`SELECT * FROM (${loaded.map((t) => `SELECT id FROM ${t}`).join(' UNION ALL ')}) u`, [])
export const writtenElsewhereUnproven = () => read(`SELECT * FROM (${pushedElsewhere.map((t) => `SELECT id FROM ${t}`).join(' UNION ALL ')}) u`, [])
export const writtenThroughBarrelUnproven = () => read(`SELECT * FROM (${pushedThroughBarrel.map((t) => `SELECT id FROM ${t}`).join(' UNION ALL ')}) u`, [])
export const starUnproven = () => read(`SELECT * FROM (${starred.map((t) => `SELECT id FROM ${t}`).join(' UNION ALL ')}) u`, [])
export const relayUnproven = () => read(`SELECT * FROM (${relayed.map((t) => `SELECT id FROM ${t}`).join(' UNION ALL ')}) u`, [])
export const cycleUnproven = () => read(`SELECT * FROM (${looped.map((t) => `SELECT id FROM ${t}`).join(' UNION ALL ')}) u`, [])
export const missingUnproven = () => read(`SELECT * FROM (${missing.map((t) => `SELECT id FROM ${t}`).join(' UNION ALL ')}) u`, [])
export const namespaceUnproven = () => read(`SELECT * FROM (${space.spaced.map((t) => `SELECT id FROM ${t}`).join(' UNION ALL ')}) u`, [])
export const defaultUnproven = () => read(`SELECT * FROM (${defaulted.map((t) => `SELECT id FROM ${t}`).join(' UNION ALL ')}) u`, [])
