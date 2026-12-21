import { trpc as api } from "./client-api";
api.health.query();
api.market.fruit.list.useQuery();
api.market.fruit.plant.useMutation();
api.market.fruit.watch.subscribe();
api.market.fruit.missing.useQuery();
unrelated.market.fruit.hidden.useQuery();
api.loop.health.query();
