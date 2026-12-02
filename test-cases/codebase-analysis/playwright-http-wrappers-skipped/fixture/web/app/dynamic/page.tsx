import { loadUser } from "../../http/dynamic";

export default async function DynamicPage() {
  await loadUser("42", "/api/users/42", [{}], "get");
  return <h1>Dynamic</h1>;
}
