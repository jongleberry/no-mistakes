import emailQueue, { orders } from "./queues";
import * as queues from "./queues";

const constDefault = emailQueue;
const constNamed = orders;
const constMember = queues.invoices;

export function send() {
  constDefault.add("const-default", {});
  constNamed.add("const-named", {});
  constMember.add("const-member", {});
}

export class Fields {
  private byDefault = emailQueue;
  private byName = orders;
  private byMember = queues.invoices;

  send() {
    this.byDefault.add("field-default", {});
    this.byName.add("field-named", {});
    this.byMember.add("field-member", {});
  }
}
