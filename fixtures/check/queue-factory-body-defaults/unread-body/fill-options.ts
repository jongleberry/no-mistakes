import type { QueueOptions } from "bullmq";

export function fillOptions(target: QueueOptions, options?: Partial<QueueOptions>) {
  target.defaultJobOptions = options?.defaultJobOptions;
}
