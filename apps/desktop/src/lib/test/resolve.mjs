// SPDX-License-Identifier: AGPL-3.0-only
// Lets `node --test` load the app's TypeScript modules as Vite does: an import
// without extension ("./score") resolves to the .ts file next to it, or to
// the folder's index.ts ("./i18n").
export async function resolve(spec, ctx, next) {
  try {
    return await next(spec, ctx);
  } catch (e) {
    if (!spec.startsWith(".") || /\.[cm]?[jt]s$/.test(spec)) throw e;
    try {
      return await next(spec + ".ts", ctx);
    } catch {
      return next(spec + "/index.ts", ctx);
    }
  }
}
