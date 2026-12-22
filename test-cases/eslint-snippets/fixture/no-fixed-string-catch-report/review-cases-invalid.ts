declare function run(): Promise<void>;
declare function makeToast(): { error(msg: string): void };
declare function useToast(): { toast: { error(msg: string): void } };
declare class Logger {
  error(msg: string): void;
}
declare const window: { toast: { error(msg: string): void } };
declare const toast: { error(msg: string): void };

const MSG = "failed";

// Factory result: const toast = makeToast()
export async function factoryToast() {
  const toast = makeToast();
  try {
    await run();
  } catch (e) {
    toast.error("Failed");
  }
}

// Constructor result: const logger = new Logger()
export async function constructedLogger() {
  const logger = new Logger();
  try {
    await run();
  } catch (e) {
    logger.error("Failed");
  }
}

// Hook destructure result: const { toast } = useToast()
export async function hookToast() {
  const { toast } = useToast();
  try {
    await run();
  } catch (e) {
    toast.error("Failed");
  }
}

// Alias of member path with both spellings configured ("x.error" and "window.toast.error")
export async function aliasedWindowToast() {
  const x = window.toast;
  try {
    await run();
  } catch (e) {
    x.error("Failed");
  }
}

// Direct alias and destructure of unbound reporter
export async function unboundAliases() {
  const showToast = toast.error;
  const { error } = toast;
  try {
    await run();
  } catch (e) {
    showToast("Failed");
    error("Failed");
  }
}

// Repeated constant in concatenation and template literal
export async function repeatedConst() {
  try {
    await run();
  } catch (e) {
    toast.error(MSG + MSG);
    toast.error(`${MSG}: ${MSG}`);
  }
}

// this.logger.error in class method and arrow function inside class method
export class Service {
  logger = new Logger();

  async handle() {
    try {
      await run();
    } catch (e) {
      this.logger.error("Failed");
    }
  }

  runWithArrow = async () => {
    try {
      await run();
    } catch (e) {
      this.logger.error("Failed");
    }
  };
}
