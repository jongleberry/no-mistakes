import { Controller, Get, Query as Key, Param } from "@nestjs/common";
import { Query } from "./other";

@Controller("tiles")
export class TileController {
  @Get()
  list(@Key("tone") tone: string, @Key("axis", String) axis: string, @Key("tone") again: string) {}

  @Get("detail")
  detail(@Param("id") id: string, @Query("foreign") foreign: string, @Key() all: unknown) {}
}
