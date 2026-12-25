export class OrderRepository {
  async add(name: string, data: unknown) {
    return { name, data };
  }

  async getJob(id: string) {
    return id;
  }
}

export const orderRepository = new OrderRepository();
