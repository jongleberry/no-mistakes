import { ClientKafka } from "@nestjs/microservices";

export const kafkaClient = new ClientKafka({});
export function createKafka(): ClientKafka {
  return new ClientKafka({});
}
