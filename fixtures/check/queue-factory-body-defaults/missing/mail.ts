import { createBareQueue } from "./create-queue";
import { QUEUES } from "./queues";

const bare = createBareQueue(QUEUES.mail);
const bareKnown = createBareQueue("known-bare");

export async function send() {
  await bare.add("welcome", {});
  await bareKnown.add("welcome", {});
}
