import React from "react";
export function LarkTile({ tag = "lark" }: { tag?: string }) {
  return (
    <>
      <button data-pw="lemon" onClick={save} />
      <i data-pw={(tag as string)!} />
      <span {...({ "data-pw": "dusk" } satisfies Record<string, string>)} />
      <em data-pw={`moon-dust` as const} />
      <b data-pw={"dawn" satisfies string} />
      <s data-pw="pond" />
      <u data-pw={`reed`} />
      <div data-pw={`twig`} />
    </>
  );
}
export const FernTile = React.memo(() => <button data-pw="fern" />);
