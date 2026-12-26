export const CHANNEL = "idle-companion:observed";
export const GAME_ID = "legends-idle";
export const SCHEMA_VERSION = 1;
export const HOST = "app.idlecompanion.host";

export interface Snapshot {
  gameId: string;
  schemaVersion: number;
  accountKey: string;
  displayName?: string;
  eventId: string;
  capturedAt: number;
  source: "live";
  sections: Record<string, unknown>;
}

export interface Status {
  paused: boolean;
  lastOk?: number;
  lastError?: string;
}
