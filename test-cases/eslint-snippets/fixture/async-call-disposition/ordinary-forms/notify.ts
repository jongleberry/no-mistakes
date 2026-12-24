import { enqueueEmail, enqueueSms } from "@app/jobs";
import * as errors from "./errors";
import { logger, reportError } from "./errors";
import type { User } from "./user";

export async function awaited(user: User, ready: boolean, pending?: Promise<void>) {
  await (user.email ? enqueueEmail(user.id) : enqueueSms(user.id));
  await (ready && enqueueEmail(user.id));
  await (pending ?? enqueueEmail(user.id));
  await (enqueueEmail(user.id) || pending);
  await (ready ? (user.email && enqueueEmail(user.id)) : undefined);
  void (ready && enqueueEmail(user.id));
}

// Returned branches stay unproven; returning or awaiting the call itself is accepted.
export function returned(user: User) {
  if (user.email) return enqueueEmail(user.id);
  return user.phone ? enqueueSms(user.id) : undefined; // report
}

export const concise = (user: User) => user.email && enqueueEmail(user.id); // report

export function caught(user: User, ready: boolean) {
  enqueueEmail(user.id).catch(console.error);
  enqueueEmail(user.id).catch(reportError);
  if (ready) enqueueSms(user.id).catch((error) => reportError(error));
  ready && enqueueEmail(user.id).catch(reportError);
}

export async function dropped(user: User, ready: boolean) {
  ready && enqueueEmail(user.id); // report
  user.email ? enqueueEmail(user.id) : undefined; // report
  await (enqueueEmail(user.id) && ready); // report
  await (enqueueEmail(user.id) ? 1 : 2); // report
  await [ready && enqueueEmail(user.id)]; // report
}

export function unproven(user: User, onError: () => void) {
  enqueueEmail(user.id).catch(); // report
  enqueueEmail(user.id).catch(onError); // report
  enqueueEmail(user.id).catch(logger.error); // report
  enqueueEmail(user.id).catch(errors); // report
  enqueueEmail(user.id).catch(console.missing); // report
  enqueueEmail(user.id).then(reportError); // report
}

export function shadowed(user: User, console: { error?: () => void }) {
  enqueueEmail(user.id).catch(console.error); // report
}
