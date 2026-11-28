// Waitlist and contact forms: client-side checks, Cloudflare Turnstile (only when
// the Worker has a site key), JSON post to /api/<kind>, success and error states.
// The Worker checks everything again; this is only for quick, friendly feedback.

declare global {
  interface Window {
    turnstile?: {
      render: (el: HTMLElement, opts: Record<string, unknown>) => string;
      getResponse: (id: string) => string | undefined;
      reset: (id: string) => void;
    };
  }
}

type Errors = Record<string, string>;

const EMAIL = /^[^\s@<>()[\]\\,;:"]+@[^\s@]+\.[^\s@]+$/;

function loadTurnstile(): Promise<void> {
  if (window.turnstile) return Promise.resolve();
  return new Promise((resolve, reject) => {
    const s = document.createElement("script");
    s.src = "https://challenges.cloudflare.com/turnstile/v0/api.js?render=explicit";
    s.async = true;
    s.onload = () => resolve();
    s.onerror = () => reject(new Error("turnstile"));
    document.head.append(s);
  });
}

for (const form of document.querySelectorAll<HTMLFormElement>("form[data-form]")) {
  const card = form.closest(".form-card")!;
  const ok = card.querySelector<HTMLElement>("[data-ok]")!;
  const msg = form.querySelector<HTMLElement>("[data-msg]")!;
  const submit = form.querySelector<HTMLButtonElement>("button[type=submit]")!;
  const label = submit.textContent!;
  const errors = JSON.parse(form.dataset.errors!) as Errors;
  const lang = form.dataset.lang!;

  // ?plan=team preselects the plan.
  const plan = new URLSearchParams(location.search).get("plan");
  const radio = plan && form.querySelector<HTMLInputElement>(`input[name=plan][value="${CSS.escape(plan)}"]`);
  if (radio) radio.checked = true;

  let widget: string | null = null;
  let captcha = false;
  const box = form.querySelector<HTMLElement>("[data-turnstile]")!;
  fetch("/api/config")
    .then((r) => (r.ok ? r.json() : {}))
    .then(async (cfg: { turnstileSiteKey?: string | null }) => {
      if (!cfg.turnstileSiteKey) return;
      captcha = true;
      await loadTurnstile();
      const root = document.documentElement;
      const dark = root.dataset.theme ? root.dataset.theme === "dark" : matchMedia("(prefers-color-scheme: dark)").matches;
      box.hidden = false;
      widget = window.turnstile!.render(box, { sitekey: cfg.turnstileSiteKey, theme: dark ? "dark" : "light", language: lang === "pt" ? "pt-br" : "en", action: form.dataset.form });
    })
    .catch(() => {});

  submit.disabled = false;

  const fieldErr = (name: string) => form.querySelector<HTMLElement>(`#err-${name}`);
  const clear = () => {
    msg.hidden = true;
    for (const el of form.querySelectorAll<HTMLElement>(".field-err")) el.hidden = true;
    for (const el of form.querySelectorAll("[aria-invalid]")) el.removeAttribute("aria-invalid");
  };
  const show = (fields: Errors) => {
    let first: HTMLElement | null = null;
    for (const [name, code] of Object.entries(fields)) {
      const el = fieldErr(name);
      const input = form.querySelector<HTMLElement>(`[name="${name}"]`);
      if (el) { el.textContent = name === "email" && code === "invalid" ? errors.email : name === "consent" ? errors.consent : errors[code] ?? errors.invalid; el.hidden = false; }
      input?.setAttribute("aria-invalid", "true");
      first ??= input;
    }
    first?.focus();
  };
  const fail = (text: string) => { msg.textContent = text; msg.hidden = false; };

  const check = (): Errors => {
    const out: Errors = {};
    for (const el of form.querySelectorAll<HTMLInputElement | HTMLSelectElement | HTMLTextAreaElement>("[required]")) {
      if (el.type === "radio") continue;
      if (el.type === "checkbox" ? !(el as HTMLInputElement).checked : !el.value.trim()) out[el.name] = "required";
    }
    const email = form.querySelector<HTMLInputElement>("[name=email]")!;
    if (email.value.trim() && !EMAIL.test(email.value.trim())) out.email = "invalid";
    return out;
  };

  form.addEventListener("submit", async (e) => {
    e.preventDefault();
    clear();
    const bad = check();
    if (Object.keys(bad).length) return show(bad);

    const data: Record<string, unknown> = Object.fromEntries(new FormData(form) as unknown as Iterable<[string, string]>);
    data.consent = form.querySelector<HTMLInputElement>("[name=consent]")!.checked;
    data.lang = lang;
    if (captcha) {
      const token = widget !== null ? window.turnstile?.getResponse(widget) : undefined;
      if (!token) return fail(errors.captchaPending);
      data.turnstileToken = token;
    }

    submit.disabled = true;
    submit.textContent = form.dataset.sending!;
    try {
      const r = await fetch(form.dataset.endpoint!, {
        method: "POST",
        headers: { "Content-Type": "application/json", Accept: "application/json" },
        body: JSON.stringify(data),
      });
      const out = (await r.json().catch(() => ({}))) as { ok?: boolean; error?: string; fields?: Errors };
      if (r.ok && out.ok) {
        const text = ok.querySelector<HTMLElement>("[data-ok-text]")!;
        const planName = form.querySelector<HTMLInputElement>("input[name=plan]:checked")?.closest("label")?.querySelector(".seg-name")?.textContent ?? "";
        text.textContent = text.dataset.template!.replace("{email}", String(data.email).trim()).replace("{plan}", planName);
        form.hidden = true;
        ok.hidden = false;
        ok.focus();
        return;
      }
      if (out.error === "invalid" && out.fields) show(out.fields);
      else fail(errors[out.error ?? ""] ?? errors.server);
    } catch {
      fail(errors.network);
    } finally {
      submit.disabled = false;
      submit.textContent = label;
      if (widget !== null && !form.hidden) window.turnstile?.reset(widget);
    }
  });
}

export {};
