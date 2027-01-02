import sql from 'sql-template-strings'

// lock-reason: prevents: double refund; writer: refund worker
export const documented = sql` FOR UPDATE`

// lock-reason: prevents: overlapping audit; writer: audit worker
export const unrelated = sql` FOR KEY SHARE`

export const bare = sql` FOR SHARE`
