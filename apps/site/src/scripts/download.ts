// Download page: put the visitor's system first, and fill in the version and
// SHA-256 of each installer from /api/releases/latest. Without JS every link
// still works; only the "detected" hint and the checksums are missing.

type Os = "windows" | "macos" | "linux";

function detect(): Os | null {
  const p = navigator.userAgent || navigator.platform;
  if (/android|iphone|ipad|ipod/i.test(p)) return null; // phones: no desktop app to offer
  if (/windows|win32|win64/i.test(p)) return "windows";
  if (/mac/i.test(p)) return "macos";
  if (/linux|x11|cros/i.test(p)) return "linux";
  return null;
}

const root = document.querySelector<HTMLElement>("[data-download]");
if (root) {
  const names = JSON.parse(root.dataset.osNames!) as Record<Os, string>;
  const primary = root.querySelector<HTMLAnchorElement>("[data-primary]")!;
  const os = detect();
  // A phone gets no desktop app: no Windows button at the top; the list of every system stays.
  if (!os && /android|iphone|ipad|ipod/i.test(navigator.userAgent)) primary.hidden = true;
  if (os) {
    const card = root.querySelector<HTMLElement>(`[data-os="${os}"]`)!;
    const first = card.querySelector<HTMLAnchorElement>("[data-file]")!;
    primary.href = first.href;
    primary.dataset.file = first.dataset.file;
    primary.textContent = root.dataset.for!.replace("{os}", names[os]);
    card.classList.add("on");
    card.parentElement!.prepend(card);
    const hint = root.querySelector<HTMLElement>("[data-detected]")!;
    hint.textContent = root.dataset.detectedText!.replace("{os}", names[os]);
    hint.hidden = false;
    // Show the matching tab of the CLI commands and the matching steps first, too.
    // (after site.ts has wired up the tabs)
    setTimeout(() => root.querySelector<HTMLButtonElement>(`[data-cli="${os}"]`)?.click(), 0);
    const col = root.querySelector<HTMLElement>(`[data-os-col="${os}"]`);
    col?.parentElement!.prepend(col);
  }

  fetch("/api/releases/latest")
    .then((r) => (r.ok ? r.json() : null))
    .then((rel: { ok: boolean; version: string; files: Record<string, string> } | null) => {
      if (!rel?.ok) return;
      const v = root.querySelector<HTMLElement>("[data-version]")!;
      v.textContent = root.dataset.versionText!.replace("{v}", rel.version);
      let missing = false;
      for (const code of root.querySelectorAll<HTMLElement>("[data-sha]")) {
        const sha = rel.files[code.dataset.sha!];
        if (sha) {
          code.textContent = sha;
          code.parentElement!.hidden = false;
        } else {
          missing = true;
        }
      }
      if (missing) {
        // This release has no desktop installers (older than v0.1.1): say so and turn the links off.
        root.querySelector<HTMLElement>("[data-missing]")!.hidden = false;
        for (const a of root.querySelectorAll<HTMLAnchorElement>("a[data-file]")) {
          if (rel.files[a.dataset.file!]) continue;
          a.removeAttribute("href");
          a.setAttribute("aria-disabled", "true");
        }
      }
    })
    .catch(() => {});
}

export {};
