export class Queue {
  async add(name: string, data: unknown) {
    return { name, data };
  }
}
