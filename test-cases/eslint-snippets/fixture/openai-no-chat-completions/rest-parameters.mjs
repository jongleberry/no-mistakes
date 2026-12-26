export function badge({ label, ...attributes }) {
  return { label, attributes };
}

export function send({ ...client }) {
  return client.chat.completions.create();
}

export function select({ chat: { ...methods } }) {
  return methods;
}
