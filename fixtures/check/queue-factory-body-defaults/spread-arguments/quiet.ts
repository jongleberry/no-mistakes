import { createQueue } from "./create-queue";

const complete = createQueue("complete", {
  connection: {},
  defaultJobOptions: { attempts: 3, removeOnComplete: true, removeOnFail: 100 },
});

export async function send(id: string) {
  await complete.add("clean", { id });
}
