const key = import.meta.env.VITE_GEMINI_API_KEY;

export async function ask(prompt: string) {
  const r = await fetch(`https://generativelanguage.googleapis.com/v1beta/models/gemini-1.5-flash:generateContent?key=${key}`, {
    method: "POST",
    body: JSON.stringify({ contents: [{ parts: [{ text: prompt }] }] }),
  });
  return r.json();
}
