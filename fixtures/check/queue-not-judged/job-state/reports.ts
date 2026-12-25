// No queue here: other clients have `getJob()` and `getCompleted()` too.
export function completedIds(report: { getCompleted(): { id: string }[] }) {
  const seen = new Set<string>();
  report.getCompleted().forEach((task) => seen.add(task.id));
  return seen;
}

export async function removeFinished(printer: any, id: string) {
  const job = await printer.getJob(id);
  if (await job.isCompleted()) {
    await job.remove();
  }
}
