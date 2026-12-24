// Values other files import and pass to a library function.
export const LOCK_JOBS = 'SELECT id FROM jobs FOR UPDATE'
export const BASE_SELECT = 'SELECT id FROM jobs'
export const SHARED_SQL = { lock: 'SELECT id FROM jobs FOR UPDATE' }
export let LATE_TEXT = ''
export default 'SELECT id FROM jobs FOR UPDATE'

export const JOB_LIMIT = 10
export enum JobStatus {
  open = 1,
  closed,
}
export const JOB_EVENT = 'job.started'

export function load() {
  LATE_TEXT = LOCK_JOBS
}

export class ClassSql {
  static readonly lock = 'SELECT id FROM jobs FOR UPDATE'
}
