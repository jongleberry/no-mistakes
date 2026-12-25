import { Queue } from "bullmq";

const parcels = new Queue("parcels");
const facade = {
  add: (name: string, data: object) => parcels.add(name, data, { attempts: 3 }),
};
export { facade as parcels };
