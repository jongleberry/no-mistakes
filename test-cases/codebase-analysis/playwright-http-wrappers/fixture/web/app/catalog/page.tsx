import { getCatalog } from "../../http/catalog";

export default async function CatalogPage() {
  const title = await getCatalog();
  return <h1>{title}</h1>;
}
