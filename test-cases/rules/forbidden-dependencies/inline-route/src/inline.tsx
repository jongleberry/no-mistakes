import { useRouter } from "next/navigation";

export function Inline() {
  const router = useRouter();
  return (
    <button
      onClick={() => {
        router.push("/admin");
      }}
    />
  );
}
