import { useRouter } from "next/navigation";

function path() {
  return "/admin";
}

export function Helper() {
  const router = useRouter();
  return <button onClick={() => router.push(path())} />;
}
