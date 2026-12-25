// The same calls on a field that aliases an import: silent for a repository,
// judged for a queue.
import { heldQueue, heldRepository } from "./held-source";
import { enqueueConfigured, makeReturnedEnqueue } from "./helpers";

export class HeldRepository {
  private readonly repo;

  constructor() {
    this.repo = heldRepository;
  }

  async literal() {
    await this.repo.add("literal", {}, { deduplication: { id: "a", mode: "debounce", ttl: 1 } });
  }

  async dynamic(deduplication: object) {
    await this.repo.add("dynamic", {}, { deduplication });
  }

  async bulk(jobs: { name: string; data: object }[]) {
    await this.repo.addBulk(jobs);
  }

  async factory(deduplication: object) {
    await enqueueConfigured(this.repo, "factory", { deduplication });
  }

  async wrapped(deduplication: object) {
    const send = makeReturnedEnqueue(this.repo, "wrapped");
    await send({}, { deduplication });
  }
}

export class HeldQueue {
  private readonly queue;

  constructor() {
    this.queue = heldQueue;
  }

  async literal() {
    await this.queue.add("literal", {}, { deduplication: { id: "a", mode: "debounce", ttl: 1 } });
  }

  async dynamic(deduplication: object) {
    await this.queue.add("dynamic", {}, { deduplication });
  }

  async bulk(jobs: { name: string; data: object }[]) {
    await this.queue.addBulk(jobs);
  }

  async factory(deduplication: object) {
    await enqueueConfigured(this.queue, "factory", { deduplication });
  }

  async wrapped(deduplication: object) {
    const send = makeReturnedEnqueue(this.queue, "wrapped");
    await send({}, { deduplication });
  }
}
