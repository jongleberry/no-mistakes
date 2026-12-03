import OpenAI from "openai";

class Client extends Client {}
new Client().chat.completions.create({});

new (class Loop extends Loop {})().chat.completions.create({});

class Base extends OpenAI {}
class Child extends Base {}
new Child().chat.completions.create({});
