import { getUser } from "../../http/users";

export default async function UsersPage() {
  await getUser("42");
  return <main>Users</main>;
}
