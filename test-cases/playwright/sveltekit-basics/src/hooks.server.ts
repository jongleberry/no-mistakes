import { logRequest } from "./lib/hook-helper";
export const handle = ({ event, resolve }: any) => {
  logRequest();
  return resolve(event);
};
