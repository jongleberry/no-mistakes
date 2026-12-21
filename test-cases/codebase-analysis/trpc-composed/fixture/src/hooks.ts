import { trpc } from "./client-api";
trpc.market.fruit.list.useInfiniteQuery();
trpc.market.fruit.hidden.useSuspenseQuery();
