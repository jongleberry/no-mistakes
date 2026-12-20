import { readUser } from '@fixture/db';

export function loadUser(id: string) {
  return readUser(id);
}

export function cached(id: string) {
  return loadUser(id);
}
