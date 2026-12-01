// SPDX-License-Identifier: AGPL-3.0-only
// Trusted Types (S18, docs/adr/0002 section 5): with require-trusted-types-for
// 'script' in the CSP, raw strings can no longer reach innerHTML. The only HTML
// the app builds itself is the printable report (export.ts reportBody), which
// escapes every value that comes from a scan; this policy is for that one use.
// Its name is allow-listed in the CSP (trusted-types svelte-trusted-html lockpick-report).

type Policy = { createHTML(s: string): unknown };
type Factory = { createPolicy(name: string, rules: { createHTML(s: string): string }): Policy };

let policy: Policy | null | undefined;

/** reportBody's output as TrustedHTML where Trusted Types exist, else the string. */
export function reportHtml(escaped: string): string {
  if (policy === undefined) {
    const tt = (globalThis as { trustedTypes?: Factory }).trustedTypes;
    policy = tt ? tt.createPolicy("lockpick-report", { createHTML: (s) => s }) : null;
  }
  // TrustedHTML is accepted wherever a string is; Svelte's {@html} passes it on.
  return (policy ? policy.createHTML(escaped) : escaped) as string;
}
