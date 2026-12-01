import { loadUsers } from "../../http/users";

export default async function UsersPage() {
  await loadUsers();
  return <h1>Users</h1>;
}
