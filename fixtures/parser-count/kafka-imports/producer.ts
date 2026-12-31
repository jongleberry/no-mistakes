import type { ClientKafka } from "@nestjs/microservices";

export function publish(registry: { status(): ClientKafka }, p: unknown) {
  registry.status().send("orders", p);
}
