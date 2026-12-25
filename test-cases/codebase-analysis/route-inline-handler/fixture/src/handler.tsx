import { useRouter } from "next/navigation";

export function B() {
  const router = useRouter();
  return (
    <button
      onClick={() => {
        router.push("/destination");
      }}
    />
  );
}
