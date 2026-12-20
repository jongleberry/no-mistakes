import { Controller, Get, Module, Version } from "@nestjs/common";
import { NestFactory } from "@nestjs/core";
import fastify from "fastify";
@Controller("owl")
class Owl {
  @Version("4")
  @Get("call")
  sing() {}
}
@Module({ controllers: [Owl] })
class Woods {}
const app = await NestFactory.create(Woods);
app.setGlobalPrefix("/park");
app.listen(3000);
const birds = fastify();
birds.register(function (birds) {
  birds.get("/egg", handler);
  birds.register(async (child) => child.get("/twig", handler), {});
}, { prefix: "/nest" });
birds.register((local) => local.get("/sky", handler));
birds.register((local) => local.get("/hidden", handler), options);
birds.route(dynamic);
const unrelated = await other.create(Woods);
unrelated.setGlobalPrefix("ignored");
@Module({})
class Blank { marker = 1; }
@Module(settings)
class External {}
const data = await read();
const info = await store.cache.read();
const value = await pending;
void info;
notify();
store.cache.sync();
