import { getPalette, paletteSize } from "../../http/palette";

export default function Page() {
  void getPalette();
  return <section>{paletteSize}</section>;
}
