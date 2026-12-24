import { loadJobs, sendEmail, sendInOrder, type User } from "./email";

export async function direct(users: User[]) {
  await Promise.all(users.map((user) => sendEmail(user))); // report
}

export async function stored(users: User[]) {
  const tasks = users.map((user) => sendEmail(user)); // report
  await Promise.all(tasks);
}

export async function settled(users: User[]) {
  const tasks = users.map((user) => sendEmail(user)); // report
  const results = await Promise.allSettled(tasks);
  return results.length;
}

export async function spread(users: User[], first: Promise<void>) {
  const tasks = users.map((user) => sendEmail(user)); // report
  await Promise.all([first, ...tasks]);
}

export async function unlisted(users: User[]) {
  const tasks = users.map((user) => sendEmail(user));
  await Promise.all(tasks);
}

export async function ids(users: User[]) {
  const tasks = users.map((user) => user.id);
  await sendInOrder(tasks);
}

export async function inTurn(users: User[]) {
  for (const user of users) await sendEmail(user);
}

export function count(users: User[]) {
  const tasks = users.map((user) => user.id);
  return tasks.length;
}

export function handedOver(users: User[], queue: { add(tasks: Promise<void>[]): void }) {
  const tasks = users.map((user) => sendEmail(user));
  queue.add(tasks);
}

export function laterCallback(users: User[]) {
  const tasks = users.map((user) => sendEmail(user));
  return () => Promise.all(tasks);
}

export async function loaded(users: User[]) {
  const jobs = await loadJobs(users.map((user) => user.id));
  await Promise.all(jobs);
}

export async function copied(users: User[]) {
  const tasks = (users.map((user) => sendEmail(user)) as Promise<void>[])!; // report
  await Promise.all(tasks);
}

export async function replaced(users: User[]) {
  let tasks = users.map((user) => sendEmail(user));
  tasks = [];
  await Promise.all(tasks);
}
