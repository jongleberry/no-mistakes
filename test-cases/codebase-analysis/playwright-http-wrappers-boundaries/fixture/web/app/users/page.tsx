import { loadWithMultipleSegments } from "../../http/multiple-segments";
import { loadWithoutSegments } from "../../http/no-segments";
import { loadUsers } from "../../http/users";

export default async function UsersPage() {
  await loadUsers();
  await loadWithMultipleSegments();
  await loadWithoutSegments();
  return <h1>Users</h1>;
}
