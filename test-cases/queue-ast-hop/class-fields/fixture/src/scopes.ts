import { Queue } from "bullmq";
import { SCOPE_IMPORTED } from "./scope-names";

export class FirstScope {
  private readonly queue: Queue;

  constructor() {
    const name = "scope-first";
    this.queue = new Queue(name);
  }

  async send() {
    await this.queue.add("first", {});
  }
}

export class SecondScope {
  private readonly queue: Queue;

  constructor() {
    const name = "scope-second";
    this.queue = new Queue(name);
  }

  async send() {
    await this.queue.add("second", {});
  }
}

export class CastBelow {
  private readonly queue = new Queue(SCOPE_CAST);

  async send() {
    await this.queue.add("cast-below", {});
  }
}

export class TemplateBelow {
  private readonly queue = new Queue(SCOPE_ALIAS);

  async send() {
    await this.queue.add("template-below", {});
  }
}

export class ImportedName {
  private readonly queue = new Queue(SCOPE_IMPORTED);

  async send() {
    await this.queue.add("imported-name", {});
  }
}

// The parameter hides the module constant, so the name is unknown.
export class ParameterName {
  private readonly queue: Queue;

  constructor(SCOPE_TEMPLATE: string) {
    this.queue = new Queue(SCOPE_TEMPLATE);
  }

  async send() {
    await this.queue.add("parameter-name", {});
  }
}

const SCOPE_CAST = "scope-cast" as const;
const SCOPE_TEMPLATE = `scope-template`;
const SCOPE_ALIAS = SCOPE_TEMPLATE;
