// SPDX-License-Identifier: AGPL-3.0-only
// The leaked key assistant (DK10): the providers' steps, from the same file Rust
// reads (src-tauri/src/leak/providers.json). The page shows the text; only Rust
// opens a provider's page, by id, so no URL from here is ever followed.

import data from "../../src-tauri/src/leak/providers.json";
import type { L } from "./types";

export interface Provider {
  id: string;
  name: string;
  url: string;
  steps: L[];
}

export const providers: Provider[] = data.providers.map((p) => ({ id: p.id, name: p.name, url: p.url, steps: p.steps }));

export function provider(id: string | null | undefined): Provider | null {
  return providers.find((p) => p.id === id) ?? null;
}

/** The host a provider's link opens, shown next to the button so the user knows where it goes. */
export function hostOf(p: Provider): string {
  try {
    return new URL(p.url).host;
  } catch {
    return "";
  }
}
