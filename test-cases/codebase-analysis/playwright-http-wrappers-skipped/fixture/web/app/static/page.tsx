import { loadStaticUser } from "../../http/static";

export default async function StaticPage() {
  await loadStaticUser();
  return <h1>Static</h1>;
}
