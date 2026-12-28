import { SEND } from "./names";

export default async function process({ name, data }) {
  switch (name) {
    case SEND:
      return handle(data);
    default:
      return refreshCache();
  }
}
