const SEND = "send";

export default async function process({ name, data }) {
  if (name === SEND) return handle(data);
  else throw new Error("unknown " + name);
}
