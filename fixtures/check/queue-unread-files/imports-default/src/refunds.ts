import refunds from "./orders";

export class Refunds {
  private readonly jobs = refunds;

  refund(id: string) {
    return this.jobs.add("refund", { id };
  }
}
