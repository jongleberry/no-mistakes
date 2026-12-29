import { cached } from "@app/data/cache";
import { readUser } from "@app/data/users";

export async function userHandler(id: string) {
  return cached(`user:${id}`, () => readUser(id));
}
