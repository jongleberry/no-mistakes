declare function run(): Promise<void>;
declare function logError(err: unknown): void;
declare function makeToast(): { error(msg: string): void };
declare function useToast(): { toast: { error(msg: string): void } };
declare class Logger {
  error(msg: string): void;
}
declare const window: { toast: { error(msg: string): void } };
declare const toast: { error(msg: string): void };

// Clean twins using the caught error
export async function factoryToastClean() {
  const toast = makeToast();
  try {
    await run();
  } catch (e) {
    toast.error(e instanceof Error ? e.message : "Failed");
  }
}

export async function constructedLoggerClean() {
  const logger = new Logger();
  try {
    await run();
  } catch (e) {
    logger.error("Failed");
    logError(e);
  }
}

export async function hookToastClean() {
  const { toast } = useToast();
  try {
    await run();
  } catch (e) {
    toast.error("Failed");
    throw e;
  }
}

export async function aliasedWindowToastClean() {
  const x = window.toast;
  try {
    await run();
  } catch (e) {
    x.error("Failed");
    const capture = () => logError(e);
    capture();
  }
}

// Direct alias and destructure clean twin
export async function unboundAliasesClean() {
  const showToast = toast.error;
  const { error } = toast;
  try {
    await run();
  } catch (e) {
    showToast("Failed");
    error("Failed");
    logError(e);
  }
}

// Real cycle between two constants stays quiet and terminates
export async function cyclicConsts() {
  const A: string = B;
  const B: string = A;
  try {
    await run();
  } catch (e) {
    toast.error(A);
  }
}

// Class method and arrow function clean twins
export class ServiceClean {
  logger = new Logger();

  async handle() {
    try {
      await run();
    } catch (e) {
      this.logger.error("Failed");
      logError(e);
    }
  }

  runWithArrow = async () => {
    try {
      await run();
    } catch (e) {
      this.logger.error("Failed");
      throw e;
    }
  };
}
