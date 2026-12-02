// SPDX-License-Identifier: AGPL-3.0-only
// Lets `node --test` load the app's TypeScript modules as Vite does: an import
// without extension ("./score") resolves to the .ts file next to it.
export async function resolve(spec, ctx, next) {
  try {
    return await next(spec, ctx);
  } catch (e) {
    if (spec.startsWith(".") && !/\.[cm]?[jt]s$/.test(spec)) return next(spec + ".ts", ctx);
    throw e;
  }
}
