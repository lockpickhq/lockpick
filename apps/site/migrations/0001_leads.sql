-- Waitlist (Pro, Team) and Enterprise contact entries. See worker/forms.ts.
CREATE TABLE leads (
  id              INTEGER PRIMARY KEY AUTOINCREMENT,
  kind            TEXT NOT NULL CHECK (kind IN ('waitlist', 'contact')),
  email           TEXT NOT NULL,
  plan            TEXT NOT NULL,           -- pro | team | enterprise
  name            TEXT,
  company         TEXT,
  projects        TEXT,                    -- waitlist: 1 | 2-5 | 6-20 | 20+
  size            TEXT,                    -- contact: company size
  message         TEXT,                    -- contact
  lang            TEXT NOT NULL,           -- en | pt
  consent_version TEXT NOT NULL,           -- version of the consent text that was accepted
  created_at      TEXT NOT NULL,
  updated_at      TEXT NOT NULL
);
CREATE UNIQUE INDEX leads_waitlist_email_plan ON leads (email, plan) WHERE kind = 'waitlist';
CREATE INDEX leads_email ON leads (email);

-- Form posts per IP per hour. key = HMAC(IP | hour); rows are deleted once the hour is over.
CREATE TABLE rate_limits (
  key        TEXT PRIMARY KEY,
  hits       INTEGER NOT NULL,
  expires_at INTEGER NOT NULL
);
