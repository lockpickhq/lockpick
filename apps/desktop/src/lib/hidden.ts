// SPDX-License-Identifier: AGPL-3.0-only
// Secrets a fix moves reach the page hidden (S2): Rust puts
// \uE000secret:<index>:<chars>\uE001 where the value was. This splits a diff
// line into plain text and those markers.

export type HiddenPart = { kind: "text"; text: string } | { kind: "secret"; index: number; chars: number };

const MARK = /\uE000secret:(\d+):(\d+)\uE001/g;

export function hiddenParts(line: string): HiddenPart[] {
  const out: HiddenPart[] = [];
  let last = 0;
  for (const m of line.matchAll(MARK)) {
    const at = m.index ?? 0;
    if (at > last) out.push({ kind: "text", text: line.slice(last, at) });
    out.push({ kind: "secret", index: Number(m[1]), chars: Number(m[2]) });
    last = at + m[0].length;
  }
  if (last < line.length || !out.length) out.push({ kind: "text", text: line.slice(last) });
  return out;
}
