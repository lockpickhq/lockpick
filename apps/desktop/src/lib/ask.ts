// SPDX-License-Identifier: AGPL-3.0-only
// The Ask panel's rules, one load per language (0.3.1). A load that fails is
// not remembered, so the next try (the panel's "Try again") asks Rust again.

export function rulesCache<R>(load: (lang: string) => Promise<R[]>) {
  const done = new Map<string, R[]>();
  return async (lang: string): Promise<R[]> => {
    const hit = done.get(lang);
    if (hit) return hit;
    const rules = await load(lang);
    done.set(lang, rules);
    return rules;
  };
}
