import { SEND } from "./names";

export default async function process({ name, data }) {
  if (name === SEND) return handle(data);
  else return refreshCache();
}
