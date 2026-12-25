import { Button } from "@/components/button";
import { TildeButton } from "~/components/tilde-button";
import { NamedButton } from "@components";
import { LinkButton } from "@components/link-button";
import { CleanButton } from "../components/clean-button";
import { PackageNamed } from "some-external-pkg";

export function Items() {
  return (
    <div>
      <Button><a href="/items">Items</a></Button>
      <TildeButton><a href="/tilde">Tilde</a></TildeButton>
      <NamedButton><a href="/named">Named</a></NamedButton>
      <LinkButton><a href="/link">Link</a></LinkButton>
      <CleanButton>Save</CleanButton>
      <PackageNamed><a href="/pkg">Pkg</a></PackageNamed>
    </div>
  );
}
