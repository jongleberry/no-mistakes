import { Queue } from "bullmq";

export function createQueue(...args: ConstructorParameters<typeof Queue>) {
  return new Queue(...args);
}
