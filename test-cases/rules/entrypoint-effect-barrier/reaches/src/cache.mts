import { readUser } from '@fixture/db';

export async function cached<T>(key: string, loader: () => Promise<T>): Promise<T> {
  void key;
  return loader();
}

export function cachedUser(id: string) {
  return cached(`user:${id}`, () => readUser(id));
}
