// Runs after a form entry is saved (in ctx.waitUntil, so it never delays or
// breaks the response). It does nothing today: there is no e-mail provider yet.
//
// To send a confirmation e-mail later (for example with Resend), see
// "E-mail de confirmação" in apps/site/README.md: add RESEND_API_KEY as a
// secret, then replace the body of this function with the fetch shown there.
// The privacy pages already say that we may write to confirm the sign-up.
import type { Lead } from "./forms";
import type { Env } from "./util";

export async function afterSubmit(_lead: Lead, _env: Env): Promise<void> {}
