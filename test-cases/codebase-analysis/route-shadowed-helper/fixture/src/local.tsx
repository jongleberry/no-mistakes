import { useRouter } from "next/navigation";

function path() {
  return "/admin";
}

export function Local() {
  const router = useRouter();
  return (
    <button
      onClick={() => {
        const path = () => "/public";
        router.push(path());
      }}
    />
  );
}
