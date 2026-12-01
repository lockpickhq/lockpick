// SPDX-License-Identifier: AGPL-3.0-only
// node --import ./src/lib/test/register.mjs --test src/lib/test/
import { register } from "node:module";
register("./resolve.mjs", import.meta.url);
