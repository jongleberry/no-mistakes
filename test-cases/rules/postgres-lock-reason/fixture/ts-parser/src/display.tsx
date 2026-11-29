import { reserveJob } from "@example/locks";

export function displayAndLock(id: number) {
  const label = <span>don't retry this job</span>;
  // lock-reason: prevents: overlapping claims; writer: worker retry
  reserveJob(id);
  return label;
}
