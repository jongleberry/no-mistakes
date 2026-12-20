import { Controller, Get, Module, Query, Version, VersioningType } from "@nestjs/common";
import { NestFactory } from "@nestjs/core";
import fastify from "fastify";

@Controller(["birds", "wings"])
class Finch {
  @Version("2")
  @Get("song")
  song(@Query("tone") tone: string) { return tone; }
}
@Module({ controllers: [Finch] })
class Aviary {}
const app = await NestFactory.create(Aviary);
app.setGlobalPrefix("api");
app.enableVersioning({ type: VersioningType.URI });
const server = fastify();
server.register(async (nest) => {
  nest.route({ method: "GET", url: "/seed", handler: async () => [] });
}, { prefix: "/feed" });
server.route({ method: "GET", url: dynamicPath, handler });
other.route({ method: "GET", url: "/fake", handler });
