const trpc = createTRPCClient();
const first = trpc;
const second = first;
second.health.query();

function nested() {
  const second = trpc;
  second.outer.list.useQuery();
  second.inner.list.useQuery();
}
