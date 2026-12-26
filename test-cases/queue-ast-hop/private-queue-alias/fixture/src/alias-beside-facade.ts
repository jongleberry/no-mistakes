import * as queues from "./shipping";

const parcels = queues.shipping;
const facade = {
  add: (name: string, data: object) => parcels.add(name, data, { attempts: 3 }),
};

export { facade as parcels };
