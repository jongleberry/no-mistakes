import { Kiln, Kiln as Oven } from "ceramics";
const MODE = `cold`;
const COPY = "cold";
Kiln.unseal(MODE);
Kiln.unseal(COPY);
Kiln.unseal("cold");
Oven.unseal(MODE);
const kiln = new Kiln({ heat: MODE });
kiln.unseal();
const oven = new Oven({ heat: MODE });
oven.unseal();
const spare = new Kiln({ heat: `cold` });
spare.unseal();
{
  const MODE = "cold";
  Kiln.unseal(MODE);
}
function open(Kiln) {
  Kiln.unseal(MODE);
}
