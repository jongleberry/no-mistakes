import { Queue } from "bullmq";
import { OrderRepository, orderRepository } from "./repository";

export class NotQueues {
  private items = new Set<string>();
  private repository: OrderRepository;
  private imported = orderRepository;
  private injected;

  constructor(injected: OrderRepository) {
    this.repository = new OrderRepository();
    this.injected = injected;
  }

  async send() {
    this.items.add("one");
    await this.repository.add("one", {});
    await this.imported.add("one", {});
    await this.injected.add("one", {});
    await this.repository.getJob("one");
  }
}

export class OtherThis {
  protected queue = new Queue("other-this");

  nested() {
    return function () {
      return this.queue.add("nested", {});
    };
  }

  nestedClass() {
    return class {
      send() {
        return this.queue.add("nested-class", {});
      }
    };
  }
}

export class Untyped {
  private anything;
  private lookup = new Map<string, string>();

  async send() {
    await this.anything.add("one", {});
    await this.lookup.add("one", {});
  }
}

export class Inherited extends OtherThis {
  send() {
    return this.queue.add("inherited", {});
  }
}
