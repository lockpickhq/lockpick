// SPDX-License-Identifier: AGPL-3.0-only
// "Now", for texts like "scanned 2 min ago". The dev mock pins it to the
// recorded scan so the state catalog's screenshots never depend on the day.
export const clock = { now: () => Date.now() };
