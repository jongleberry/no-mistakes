import { openTransaction } from '@example/db';

export async function queryAfterKnownBranches() {
  const tx = await openTransaction();
  let statement = 'SELECT 1';
  if (false) {
    statement = 'SELECT 99';
  } else if (true) {
    statement = 'SELECT 2';
  }
  await tx.query(statement);
}

export async function queryAfterAlternateExit(run: boolean) {
  const tx = await openTransaction();
  let statement = 'SELECT 3';
  if (run) {
    statement = 'SELECT 4';
  } else {
    throw new Error('cancelled');
  }
  await tx.query(statement);
}

export async function queryAfterEarlyReturn(stop: boolean) {
  const tx = await openTransaction();
  if (stop) {
    return;
  }
  await tx.query('SELECT 7');
}

export async function queryAfterJoiningBranches(flag: boolean) {
  const tx = await openTransaction();
  let statement = 'SELECT 0';
  if (flag) {
    statement = 'SELECT 5';
  } else {
    statement = 'SELECT 6';
  }
  await tx.query(statement);
}
