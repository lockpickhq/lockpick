import OpenAI from "openai";
import { Ratelimit } from "@upstash/ratelimit";
import { getServerProfile } from "@/lib/server/helpers";

import { Redis } from "@upstash/redis";

const limiter = new Ratelimit({ redis: Redis.fromEnv(), limiter: Ratelimit.slidingWindow(20, "1 m") });

export async function POST(request: Request) {
  const profile = await getServerProfile();
  const { success } = await limiter.limit(profile.user_id);
  if (!success) return new Response("Too many requests", { status: 429 });
  const { messages } = await request.json();
  const openai = new OpenAI({ apiKey: profile.openai_api_key });
  const out = await openai.chat.completions.create({ model: "gpt-4o-mini", messages });
  return Response.json(out);
}
