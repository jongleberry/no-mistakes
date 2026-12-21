import { Controller, Get, Module, Version, VersioningType } from "@nestjs/common";
import { NestFactory } from "@nestjs/core";
import fastify from "fastify";

@Controller("reeds")
class Reed {
  @Version("3")
  @Get("leaf")
  leaf() {}
}
@Module({ controllers: [Reed] })
class Marsh {}
@Module({ controllers: [] })
class Grove {}

const amber = await NestFactory.create(Marsh);
amber.setGlobalPrefix("amber");
amber.enableVersioning({ type: VersioningType.URI });
const cloudy = await NestFactory.create(Marsh);
cloudy.setGlobalPrefix(dynamicPrefix);
const jade = await NestFactory.create(Marsh);
jade.setGlobalPrefix("jade");
const other = await NestFactory.create(Grove);
other.setGlobalPrefix("unrelated");

const east = fastify();
const west = fastify();
east.register(async (local) => local.get("/bud", handler), { prefix: "/east" });
west.register(async (local) => local.get("/bud", handler), { prefix: "/west" });
