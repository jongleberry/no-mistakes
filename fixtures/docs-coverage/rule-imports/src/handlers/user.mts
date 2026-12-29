import { readUser } from "@app/data/users";

export async function userHandler(id: string) {
  return readUser(id);
}
