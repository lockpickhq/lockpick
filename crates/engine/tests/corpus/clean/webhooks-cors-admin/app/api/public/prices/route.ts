const ALLOWED = new Set(["https://store.example.com", "https://www.store.example.com"]);

export async function GET(req: Request) {
  const origin = req.headers.get("origin") ?? "";
  const headers: Record<string, string> = { Vary: "Origin" };
  if (ALLOWED.has(origin)) {
    headers["Access-Control-Allow-Origin"] = origin;
    headers["Access-Control-Allow-Credentials"] = "true";
  }
  return Response.json([{ id: "basic", amount: 900 }], { headers });
}
