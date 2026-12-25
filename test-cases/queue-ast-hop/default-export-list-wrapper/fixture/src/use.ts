import { default as jobsQueue } from "./queue";
import { makeReturnedEnqueue } from "./wrappers";

const enqueueSend = makeReturnedEnqueue(jobsQueue, "send");

export async function run() {
  await enqueueSend({ id: 1 }, {});
}
