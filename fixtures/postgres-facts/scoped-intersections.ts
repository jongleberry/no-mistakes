import type { TxExecutor as Run } from '@example/db'

export function direct(run: ({ label: string } & Run)) {
  return run('SELECT id FROM direct_call')
}

export function wrapped(run: Readonly<Run & { label: string }>) {
  return run.query('SELECT id FROM wrapped_member')
}

export function generic(run: Run<string> & { label: string }) {
  return run.query('SELECT id FROM generic_member')
}

export function destructured({ run }: { run: Run & {} } & { label: string }) {
  return run('SELECT id FROM destructured_call')
}

export function other(run: Other & { label: Run }) {
  return run('SELECT id FROM unrelated')
}

export function container(run: Box<Run>) {
  return run('SELECT id FROM container')
}
