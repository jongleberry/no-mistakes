import { readUser } from '../db.mjs';

export async function directHandler() {
  return readUser('direct');
}
