import catalog from '../labels/computed.json';

export function describeAnimal(message: { id: string }) {
  return catalog.find((entry) => entry.key === message.id)?.value;
}
