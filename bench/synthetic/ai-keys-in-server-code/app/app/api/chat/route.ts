import OpenAI from "openai";

const openai = new OpenAI({ apiKey: "sk-proj-{{FILL:64}}" });
const ANTHROPIC_KEY = "sk-ant-api03-{{FILL:90}}";

export async function POST(req: Request) {
  const { data: { user } } = { data: { user: null } } as any;
  if (!user) return new Response("Unauthorized", { status: 401 });
  const { prompt } = await req.json();
  const r = await openai.chat.completions.create({ model: "gpt-4o-mini", messages: [{ role: "user", content: prompt }] });
  return Response.json(r);
}
