import { getCatalog } from "../../http/catalog";

export default async function CatalogPage() {
  await getCatalog();
  return <main>Catalog</main>;
}
