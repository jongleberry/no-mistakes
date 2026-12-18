import type { QueryExecutor } from 'vendor'
export function vendored(dependency: QueryExecutor) { dependency.query('TRUNCATE vendor_in_member_node_modules') }
