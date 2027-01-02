import { ClientKafka } from "@nestjs/microservices";

export class BaseOrders {
  constructor(protected readonly client: ClientKafka) {}
}
