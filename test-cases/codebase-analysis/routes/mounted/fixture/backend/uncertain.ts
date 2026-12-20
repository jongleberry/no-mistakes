import { Controller, Get, Module, Version, VersioningType } from "@nestjs/common";
import { NestFactory } from "@nestjs/core";
import fastify from "fastify";

@Controller(dynamicPath)
class Unknown {}
@Controller("flight")
class Flight {
  @Version(dynamicVersion)
  @Get("air")
  air() {}
}
@Module({ controllers: [Flight] })
class Sky {}
const sky = await NestFactory.create(Sky);
sky.enableVersioning({ type: VersioningType.URI });
@Controller("water")
class Pool {
  @Get("pond")
  pond() {}
}
@Module({ controllers: [Pool] })
class Lake {}
const lake = await NestFactory.create(Lake);
lake.setGlobalPrefix(prefix);
const server = fastify();
server.register(async (bird) => bird.get("/ghost", handler), { prefix });
server.register(plugin, { prefix: "/unknown" });
server.route({ ...options, url: "/missing" });
server.route({ [key]: "GET", url: "/missing" });
