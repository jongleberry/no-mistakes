import { SEND } from "./names";

export default async function process({ name, data }) {
  const input = data;
  if (name === SEND) return handle(data);
  else return save(input);
}
