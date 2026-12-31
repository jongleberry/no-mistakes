import * as ms from "@nestjs/microservices";
import kafkaDefault from "kafkajs";
import * as kafkaNs from "kafkajs";
import { Producer } from "kafkajs";

type ParenKafka = (ms.ClientKafka);
type OnlyNull = null | undefined;
type BadQualified = typeof ms extends never ? string : never;

export class CoverageOrders {
  accessor x = 1;
  static client: ParenKafka = new ms.ClientKafka({});
  static {
    const _nullOnly: OnlyNull = null;
    const _bad: BadQualified = "" as never;
    void _nullOnly;
    void _bad;
  }

  private factory = ms.ClientProxyFactory.create({ transport: ms.Transport.KAFKA });
  private tcpFactory = ms.ClientProxyFactory.create({ transport: ms.Transport.TCP });

  run(
    producer: Producer,
    consumer: { subscribe: (input: Record<string, unknown>) => void },
    extra: Record<string, unknown>,
  ) {
    const pkg = new kafkaNs.Producer();
    const defPkg = new kafkaDefault.Kafka();
    const badFactory = ms.ClientProxyFactory.create({ ...extra });
    const notObj = ms.ClientProxyFactory.create("invalid" as never);
    this.factory.send("order.ns_factory");
    this.tcpFactory.send("fake.tcp");
    badFactory.send("fake.bad_factory");
    notObj.send("fake.not_obj");
    producer.send(`order.tpl`);
    pkg.send("order.pkg_ns");
    void defPkg;
    consumer.subscribe({ ...extra, topics: ["order.sub_spread"] });
    consumer.subscribe({ topics: "not-an-array" });
    producer.send({ topic: `order.${extra}` });
  }
}
