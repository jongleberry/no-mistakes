import { serverApi } from "./client";

const CATALOG_URL = "/v1/catalog";

export async function getCatalog() {
  return serverApi.get(CATALOG_URL);
}
