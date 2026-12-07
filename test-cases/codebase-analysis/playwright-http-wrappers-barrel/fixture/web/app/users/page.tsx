import { usersApi } from "../../http";

export default async function UsersPage() {
  await usersApi.list();
  return <main>Users</main>;
}
