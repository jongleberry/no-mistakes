import { Queue } from "bullmq";

export const controlQueue = new Queue("defaults-control", {
  defaultJobOptions: { removeOnComplete: false, removeOnFail: false },
});

export const queues = {
  email: new Queue("defaults-object", {
    defaultJobOptions: { removeOnComplete: false, removeOnFail: false },
  }),
};

export class Holder {
  private readonly queue = new Queue("defaults-field", {
    defaultJobOptions: { removeOnComplete: false, removeOnFail: false },
  });
}

export default new Queue("defaults-export", {
  defaultJobOptions: { removeOnComplete: false, removeOnFail: false },
});
