// SPDX-License-Identifier: AGPL-3.0-only
// The entries of whats-new.json, built into the app (no network).
import data from "./whats-new.json";
import type { NewsEntry } from "./news";

export const entries = data.versions as NewsEntry[];
