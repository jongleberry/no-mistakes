import { Queue } from "bullmq";

export const mailQueue = new Queue("mail");
export const MailStatus = ({ sent }) => <p>{sent ? "Sent" : "Waiting"}</p>;
