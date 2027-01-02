import { Broadcast, BroadcastWorker } from "glide-mq";

const b = new Broadcast("blk", {});
new BroadcastWorker("blk", async () => {}, { subjects: ["orders.*"] });

export const go = () => {
  { const subject = "nope.x"; void subject; }
  return b.publish(subject, {});
};
const subject = "orders.created";
export const plain = (subject: string) => b.publish(subject, {});
export const destructured = ({ subject }: { subject: string }) => b.publish(subject, {});
export const optional = (subject = "orders.default") => b.publish(subject, {});
export const rest = (...subject: string[]) => b.publish(subject as any, {});
export function loops(xs: string[]) {
  for (const subject of xs) b.publish(subject, {});
  for (const subject in xs) b.publish(subject, {});
  for (let subject = "orders.initial"; subject; subject = "") b.publish(subject, {});
  try { throw xs; } catch (subject) { b.publish(subject as string, {}); }
}
export function nested() {
  const subject = "orders.outer";
  function inner() {
    const subject = "orders.inner";
    b.publish(subject, {});
  }
  inner();
  { const subject = "orders.block"; b.publish(subject, {}); }
  b.publish(subject, {});
}
