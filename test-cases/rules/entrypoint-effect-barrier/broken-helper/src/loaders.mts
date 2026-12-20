import { readUser } from '@fixture/db';

export function load() {
  return readUser('viewer');
