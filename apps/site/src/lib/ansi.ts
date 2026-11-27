// Converts the recorded CLI output (ANSI SGR escapes) to HTML lines with classes.
// Only the codes the Lockpick CLI actually emits are mapped; anything else is dropped.

const FG: Record<string, string> = {
  "32": "g", // green: ✓, fix
  "91": "r", // bright red: critical
  "38;5;208": "o", // orange: high
  "38;5;179": "y", // brand/medium
  "38;5;110": "b", // file paths
  "38;5;111": "b2",
  "38;5;248": "m", // low
};

const esc = (s: string) => s.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;");

/** Returns one HTML string per output line. */
export function ansiToLines(input: string): string[] {
  const src = input.replace(/\r\n/g, "\n"); // checkouts with autocrlf
  const lines: string[] = [];
  let cur = "";
  let st = { bold: false, dim: false, inv: false, fg: "" };
  const re = /\x1b\[([0-9;]*)m/g;
  const push = (text: string) => {
    for (const [i, part] of text.split("\n").entries()) {
      if (i > 0) {
        lines.push(cur);
        cur = "";
      }
      if (!part) continue;
      const cls = [st.bold && "B", st.dim && "D", st.inv && "I", st.fg].filter(Boolean).join(" ");
      cur += cls ? `<span class="${cls}">${esc(part)}</span>` : esc(part);
    }
  };
  let last = 0;
  for (const m of src.matchAll(re)) {
    push(src.slice(last, m.index));
    last = m.index! + m[0].length;
    const code = m[1] || "0";
    if (code === "0") st = { bold: false, dim: false, inv: false, fg: "" };
    else if (code === "1") st.bold = true;
    else if (code === "2") st.dim = true;
    else if (code === "7") st.inv = true;
    else if (FG[code]) st.fg = FG[code];
  }
  push(src.slice(last));
  if (cur) lines.push(cur);
  // Trim leading/trailing blank lines (the CLI pads its output).
  while (lines.length && !lines[0].trim()) lines.shift();
  while (lines.length && !lines.at(-1)!.trim()) lines.pop();
  return lines;
}

export const stripAnsi = (s: string) => s.replace(/\x1b\[[0-9;]*m/g, "");
