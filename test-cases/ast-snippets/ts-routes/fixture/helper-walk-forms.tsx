import Link from "next/link";
import { redirect, useRouter } from "next/navigation";
import { userPath as to } from "./paths";

export function Forms({ ready, items, kind }) {
  const router = useRouter();
  try {
    router.push(to());
  } catch {
    router.push(to());
  } finally {
    router.push(to());
  }
  switch (kind) {
    case "a":
      router.push(to());
      break;
    default:
      redirect(to());
  }
  for (let i = 0; i < 1; i++) router.push(to());
  for (const item of items) router.push(to());
  for (const key in items) router.push(to());
  while (ready) router.push(to());
  do router.push(to());
  while (ready);
  void router.push(to());
  new Promise((done) => done(router.push(to())));
  save({ onSuccess: () => router.push(to()) });
  router?.push(to());
  const array = [<Link href={to()}>a</Link>];
  const object = { link: <Link href={to()}>o</Link> };
  const prop = <Layout nav={<Link href={to()}>p</Link>} />;
  throw new Error(`${router.push(to())}`);
  return <button onClick={() => router.push(to())} />;
}

export class Store {
  field = () => redirect(to());
  method() {
    redirect(to());
  }
  static {
    redirect(to());
  }
}

namespace Inner {
  redirect(to());
}

export const link = (
  <Link
    href={{
      pathname: to(),
    }}
  />
);

export const item = {
  href: {
    pathname: to(),
  },
};
