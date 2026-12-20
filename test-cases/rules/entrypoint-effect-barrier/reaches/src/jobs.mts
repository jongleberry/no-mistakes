import { readUser } from '@fixture/db';

export async function jobRead() {
  return readUser('job');
}
