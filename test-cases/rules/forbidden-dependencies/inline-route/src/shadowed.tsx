export function Shadowed() {
  return (
    <button
      onClick={(router) => {
        router.push("/admin");
      }}
    />
  );
}
