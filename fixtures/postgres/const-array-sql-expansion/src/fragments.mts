export const SUMMARY_CTE = `, summary AS (
  SELECT count(*) FROM purged
)`

export const EXTRA_FILTER = 'AND archived_at IS NULL'

export const PREFIX = 'app_'
export let MUTABLE_PREFIX = 'app_'
export const SHADOW_IMPORT = 's'
export const BANNED_OFFSET_CTE = `, paged_audit AS (
  SELECT id FROM catalogs ORDER BY id LIMIT 1 OFFSET 1
)`

export let MUTABLE_CTE = `, mutable AS (
  SELECT count(*) FROM purged
)`

export { REEXPORTED_CTE } from './reexported.mts'
