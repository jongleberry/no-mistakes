import { serverApi } from "@app/client";

const BASE = "/v1/orders" as const;
const ALIAS = BASE;
const STATIC_TEMPLATE = `${BASE}/summary`;
const EMPTY = ``;
const FULL_URL = "https://example.test/v1/orders";
const C1 = BASE;
const C2 = C1;
const C3 = C2;
const C4 = C3;
const C5 = C4;
const C6 = C5;
const C7 = C6;
const C8 = C7;
const C9 = C8;
const B0 = "/v1";
const B1 = `${B0}${B0}${B0}${B0}`;
const B2 = `${B1}${B1}${B1}${B1}`;
const B3 = `${B2}${B2}${B2}${B2}${B2}`;

export function run(base: string, id: string, itemId: string, status: string, getUrl: () => string, spread: [string]) {
  let mutable = "/v1/mutable";
  const localTemplate = `${BASE}/${id}`;
  const externalTemplate = `https://example.test/v1/orders/${id}`;
  const dynamicAlias = id;

  serverApi.get(ALIAS);
  serverApi.get(STATIC_TEMPLATE);
  serverApi.get(localTemplate);
  serverApi.get(`${BASE}/${id}/items/${itemId}/`);
  serverApi.get(`/v1/orders?status=${status}`);
  serverApi.get(`/?lang=${status}`);
  serverApi.get(`/v1/${"literal"}/${id}`);
  serverApi.get(("/v1/paren" as const) satisfies string);
  serverApi.get(FULL_URL);

  serverApi.get(`${base}/v1/orders`);
  serverApi.get(`/${id}`);
  serverApi.get(mutable);
  serverApi.get(dynamicAlias);
  serverApi.get(EMPTY);
  serverApi.get(C9);
  serverApi.get(B3);
  serverApi.get(`${B3}/end`);
  serverApi.get(externalTemplate);
  serverApi.get(getUrl());
  serverApi.get(...spread);
}
