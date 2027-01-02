import sql from 'sql-template-strings'
// lock-reason: prevents: double refund; writer: refund worker
export const part = sql` FOR UPDATE`
export const bare = sql` FOR SHARE`
