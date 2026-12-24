import Link from "next/link";
import { redirect, useRouter } from "next/navigation";

export function Forms({ ready, items, kind }) {
  const router = useRouter();
  try {
    router.push("/try");
  } catch {
    router.push("/catch");
  } finally {
    router.push("/finally");
  }
  switch (kind) {
    case "a":
      router.push("/switch");
      break;
    default:
      redirect("/switch-default");
  }
  for (let i = 0; i < 1; i++) router.push("/for");
  for (const item of items) router.push("/for-of");
  for (const key in items) router.push("/for-in");
  while (ready) router.push("/while");
  do router.push("/do");
  while (ready);
  void router.push("/void");
  new Promise((done) => done(router.push("/new-promise")));
  save({ onSuccess: () => router.push("/on-success") });
  router?.push("/optional");
  const array = [<Link href="/array">a</Link>];
  const object = { link: <Link href="/object">o</Link> };
  const prop = <Layout nav={<Link href="/prop">p</Link>} />;
  throw new Error(`${router.push("/template")}`);
  return <button onClick={() => router.push("/inline-handler")} />;
}

export async function load() {
  await fetch("/api/awaited");
  await router?.fetch("/api/awaited-member");
}

export class Store {
  field = () => redirect("/class-field");
  method() {
    redirect("/class-method");
  }
  static {
    redirect("/static-block");
  }
}

namespace Inner {
  redirect("/namespace");
}
