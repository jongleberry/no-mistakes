const trpc = createTRPCClient();
const first = trpc;
const second = first;
second.health.query();
