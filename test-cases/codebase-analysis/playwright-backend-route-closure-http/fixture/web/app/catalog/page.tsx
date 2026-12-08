import { getCatalog } from "../../http/catalog";

export default async function CatalogPage() {
  const title = await getCatalog();
  return (
    <main>
      <h1>{title}</h1>
      <a href="/api/catalog">Catalog API</a>
    </main>
  );
}
