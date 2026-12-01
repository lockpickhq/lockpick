const STRIPE_KEY = "sk_live_{{FILL:32}}";

export async function pay(amount: number) {
  return fetch("https://api.stripe.com/v1/payment_intents", {
    method: "POST",
    headers: { Authorization: `Bearer ${STRIPE_KEY}` },
    body: new URLSearchParams({ amount: String(amount), currency: "brl" }),
  });
}
