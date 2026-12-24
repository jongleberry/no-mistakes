import { Badge } from "@/Badge";
import { cents } from "@/format/index.js";
import { theme } from "@/theme";
import { env } from "@/env";
import { gone } from "@/gone";
import { kit } from "@vendor/kit";
import { red } from "@tokens/colors";
import { space } from "@acme/tokens";
import { stamp } from "@shared/stamp";
import type { Props } from "@/props";

export const Card = (props: Props) => (
  <article {...props} data-meta={[cents, theme, env, gone, kit, red, space, stamp]}>
    <Badge />
  </article>
);
