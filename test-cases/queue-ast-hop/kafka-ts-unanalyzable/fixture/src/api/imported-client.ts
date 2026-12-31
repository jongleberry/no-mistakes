import { createKafka, kafkaClient } from "./kafka-instance";

export function importedClients(o: unknown) {
  kafkaClient.send("order.instance", o);
  const client = createKafka();
  client.send("order.factory", o);
}
