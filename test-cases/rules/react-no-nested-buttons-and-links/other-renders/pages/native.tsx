export function Native({ on, t }: { on: boolean; t: (key: string) => string }) {
  return (
    <>
      <button type="button">{on ? <a href="/x">x</a> : null}</button>
      <button type="button">{on ? "Hide" : "Show"}</button>
      <button type="button">{t("save")}</button>
    </>
  );
}
