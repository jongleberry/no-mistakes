import { queue } from "./queues";

queue.addBulk(ids.map((id) => ({ name: "object-body", data: { id } })));
queue.addBulk(ids.map((id) => {
  if (!id) return { name: "early-return" };
  const nested = () => ({ name: "not-arrow" });
  function helper() {
    return { name: "not-function" };
  }
  class Job {
    build() {
      return { name: "not-method" };
    }
  }
  return { name: "block-return" };
}));
queue.addBulk(ids.map(function (id) {
  return { name: "function-return" };
}));
queue.addBulk(ids.map((id) => (id ? { name: "then" } : id > 1 ? { name: "else" } : { name: "then" })));
queue.addBulk((ids?.map((id) => ({ name: "wrapped" }) satisfies Job) as Job[]));
queue.addBulk(ids.map((id) => ({ name: dynamic })));
queue.addBulk(ids.map((id) => ({ data: { name: "no-name" } })));
queue.addBulk(ids.flatMap((id) => [{ name: "flat-map" }]));
queue.addBulk(ids.map(toJob));
queue.addBulk(ids["map"]((id) => ({ name: "computed" })));

function hidden(queue) {
  queue.addBulk(ids.map((id) => ({ name: "hidden" })));
}
