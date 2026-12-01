// SPDX-License-Identifier: AGPL-3.0-only
// The catalogs' shape, checked by the compiler (D30): `npm run check` fails when
// pt.ts misses a key of en.ts, has one en.ts does not, or a text's {placeholders}
// differ between the two. t() also refuses a call that leaves a placeholder out.

import type { en } from "./en";

/** A plain text, or the forms of a text that depends on the count {n}. */
export type Text = string | { readonly one: string; readonly other: string };

export type Key = keyof typeof en;
export type Catalog = { readonly [K in Key]: Text };

/** Keys whose text has no placeholders: safe to pass around and call t(key) on. */
export type PlainKey = { [K in Key]: [VarsOf<(typeof en)[K]>] extends [never] ? K : never }[Key];

/** "{n} of {total}" -> "n" | "total" */
type Holes<S extends string> = S extends `${string}{${infer V}}${infer R}` ? V | Holes<R> : never;
export type VarsOf<T> = T extends string
  ? Holes<T>
  : T extends { one: infer A extends string; other: infer B extends string }
    ? Holes<A> | Holes<B>
    : never;

/** The arguments t(key, ...) needs: none, or every placeholder of the English text. */
export type ArgsOf<K extends Key> = [VarsOf<(typeof en)[K]>] extends [never]
  ? [vars?: Record<string, never>]
  : [vars: Record<VarsOf<(typeof en)[K]>, string | number>];

/** Keys whose placeholders differ between two catalogs: `never` when they agree. */
export type Mismatch<A extends Catalog, B extends Catalog> = {
  [K in Key]: [VarsOf<A[K]>] extends [VarsOf<B[K]>] ? ([VarsOf<B[K]>] extends [VarsOf<A[K]>] ? never : K) : K;
}[Key];
