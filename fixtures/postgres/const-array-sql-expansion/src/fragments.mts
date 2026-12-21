export const SUMMARY_CTE = `, summary AS (
  SELECT count(*) FROM purged
)`

export const EXTRA_FILTER = 'AND archived_at IS NULL'

export let MUTABLE_CTE = `, mutable AS (
  SELECT count(*) FROM purged
)`

export { REEXPORTED_CTE } from './reexported.mts'
