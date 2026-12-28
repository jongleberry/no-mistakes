const SEND = "send";

export default async function process({ name, data }) {
  const input = data;
  if (name === SEND) return handle(data);
  return save(input);
}
