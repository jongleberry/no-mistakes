import { Queue } from "bullmq";
import { IMPORTED } from "./names";

const parcels = new Queue(IMPORTED);
const facade = {
  add: (name: string, data: object) => parcels.add(name, data, { attempts: 3 }),
};
export { facade as parcels };
