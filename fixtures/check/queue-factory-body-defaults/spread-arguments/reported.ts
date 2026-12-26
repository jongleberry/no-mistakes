import { Queue } from "bullmq";
import { createQueue } from "./create-queue";

const shared: ConstructorParameters<typeof Queue> = ["direct", { connection: {} }];

const kept = createQueue("kept", {
  connection: {},
  defaultJobOptions: { attempts: 3, removeOnComplete: true, removeOnFail: false },
});
const bare = createQueue("bare");
const direct = new Queue(...shared);

export async function send(id: string) {
  await kept.add("kept at the call", { id });
  await bare.add("not judged", { id });
  await direct.add("not judged", { id });
}
