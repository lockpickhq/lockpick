import OpenAI from "openai";
import { getServerProfile } from "@/lib/server/helpers";

// Each user pastes their own OpenAI key in settings: they pay for their calls.
export async function POST(request: Request) {
  const profile = await getServerProfile();
  if (!profile.openai_api_key) return new Response("Add your OpenAI key in settings", { status: 400 });
  const openai = new OpenAI({ apiKey: profile.openai_api_key });
  const { input } = await request.json();
  const out = await openai.chat.completions.create({ model: "gpt-4o-mini", messages: [{ role: "user", content: input }] });
  return Response.json({ text: out.choices[0]?.message.content ?? "" });
}
