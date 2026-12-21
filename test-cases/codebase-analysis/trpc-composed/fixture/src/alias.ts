import { trpc } from "./client-api";

const api = trpc;
api.health.query();

function unrelated() {
  const api = other;
  api.market.fruit.hidden.useQuery();
}
