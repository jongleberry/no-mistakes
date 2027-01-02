type Palette = Pick<typeof import("../lib/ink"), "Paint" | "Primer">;
export function sample(palette: Palette) {
  palette.Paint("red");
  new palette.Paint();
  palette.Primer("gray");
}

export function alias(palette: Pick<typeof import("../lib/ink"), "Tint">) {
  new palette.Tint();
}

type Barrel = typeof import("../lib/index");
export function nested(palette: Omit<Pick<Barrel, "Finish" | "Primer">, "Primer">) {
  palette.Finish("blue");
}

export function reexport(palette: Pick<typeof import("../lib/index"), "Paint">) {
  new palette.Paint();
}

export function excluded(palette: Omit<Palette, "Paint">) {
  // @ts-expect-error An incomplete edit can still call the omitted member.
  palette.Paint("black");
}
