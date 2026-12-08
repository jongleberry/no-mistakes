import { usersApi } from "../../http/outer";

export default async function OuterUsersPage() {
  await usersApi.list();
  return <main>Outer Users</main>;
}
