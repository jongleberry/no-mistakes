import React from "react";
export function LarkTile({ tag }: { tag?: string }) {
  return (
    <>
      <button onClick={save} />
      <i data-pw={(tag as string)!} />
      <span {...({ "data-testid": "dusk" } satisfies Record<string, string>)} />
      <em data-pw={`MoonDust` as const} />
      <b data-pw={"" satisfies string} />
      <s data-pw="pond" />
      <u data-pw={`pond`} />
      <div data-pw={`twig${tag}`} />
    </>
  );
}
export const FernTile = React.memo(() => <button />);
