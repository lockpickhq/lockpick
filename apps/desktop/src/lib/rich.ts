// SPDX-License-Identifier: AGPL-3.0-only
// The engine's texts mark code with backticks. Split them so the screens can
// draw the code as code, with no HTML built from text.

export function chunks(text: string): { code: boolean; s: string }[] {
  return text
    .split(/(`[^`]+`)/)
    .filter(Boolean)
    .map((s) => (s.startsWith("`") && s.endsWith("`") ? { code: true, s: s.slice(1, -1) } : { code: false, s }));
}
