import type { Socket } from "node:net";
import type { Redis } from "ioredis";
import type { Client, PoolClient } from "pg";
import type { Pool } from "generic-pool";
import type { Pool as PassedOn } from "./other-pool";

export class SocketField {
  constructor(private readonly target: Socket) {}

  async run(url: string) {
    const connection = await this.target.connect();
    try {
      await fetch(url);
    } finally {
      connection.release();
    }
  }
}

export class RedisField {
  constructor(private readonly target: Redis) {}

  async run(url: string) {
    const connection = await this.target.connect();
    try {
      await fetch(url);
    } finally {
      connection.release();
    }
  }
}

export class ClientField {
  constructor(private readonly target: Client) {}

  async run(url: string) {
    const connection = await this.target.connect();
    try {
      await fetch(url);
    } finally {
      connection.release();
    }
  }
}

export class PoolClientField {
  constructor(private readonly target: PoolClient) {}

  async run(url: string) {
    const connection = await this.target.connect();
    try {
      await fetch(url);
    } finally {
      connection.release();
    }
  }
}

export class OtherPackageField {
  constructor(private readonly target: Pool) {}

  async run(url: string) {
    const connection = await this.target.connect();
    try {
      await fetch(url);
    } finally {
      connection.release();
    }
  }
}

export class OtherReExportField {
  constructor(private readonly target: PassedOn) {}

  async run(url: string) {
    const connection = await this.target.connect();
    try {
      await fetch(url);
    } finally {
      connection.release();
    }
  }
}

export class AnyField {
  constructor(private readonly target: any) {}

  async run(url: string) {
    const connection = await this.target.connect();
    try {
      await fetch(url);
    } finally {
      connection.release();
    }
  }
}

export class NoAnnotation {
  private target;

  constructor(target) {
    this.target = target;
  }

  async run(url: string) {
    const connection = await this.target.connect();
    try {
      await fetch(url);
    } finally {
      connection.release();
    }
  }
}
