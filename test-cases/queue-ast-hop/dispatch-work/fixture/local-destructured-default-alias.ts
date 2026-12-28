const SEND = "send";

export default async function process({ name, data }) {
  const input = data;
  switch (name) {
    case SEND:
      return handle(data);
    default:
      return save(input);
  }
}
