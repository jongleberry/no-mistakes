import OpenAI from "openai";

class Client extends OpenAI {}
new Client().chat.completions.create({});
new (class extends OpenAI {})().chat.completions.create({});
class Plain {}
class Local extends Plain {}
new Local().chat.completions.create({});
class Missing extends NotAClient {}
new Missing().chat.completions.create({});
