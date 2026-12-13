export function choose(flag: boolean) {
  if (flag) {
    return class {
      read() {
        return 1;
      }
    };
  }
  return class {
    read() {
      return 1;
    }
  };
}
export const create = (flag: boolean) => flag
  ? class {
      read() {
        return 2;
      }
    }
  : class {
      read() {
        return 2;
      }
    };
export function select(key: string) {
  switch (key) {
    case "a":
      return class {
        read() {
          return 3;
        }
      };
    default:
      return class {
        read() {
          return 3;
        }
      };
  }
}
export function wrap(useFirst: boolean) {
  if (useFirst) {
    return (class {
      run() {
        return 5;
      }
    } as unknown);
  } else {
    return class {
      run() {
        return 5;
      }
    };
  }
}
