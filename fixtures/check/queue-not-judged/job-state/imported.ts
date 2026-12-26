import { printer } from "./printer";
import { mail } from "./queue";

export async function retryMail(id: string) {
  const job = await mail.getJob(id);
  if ((await job?.getState()) === "failed") await job?.retry();
}

export async function retryPrint(id: string) {
  const job = await printer.getJob(id);
  if ((await job?.getState()) === "failed") await job?.retry();
}
