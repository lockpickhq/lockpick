// GENERATED from packages/tokens/tokens-v3.json by scripts/build.mjs. Do not edit.
export declare const tokens: {
  readonly "font": {
    readonly "sans": "\"Geist Variable\", ui-sans-serif, system-ui, -apple-system, \"Segoe UI\", sans-serif";
    readonly "mono": "\"Geist Mono Variable\", ui-monospace, SFMono-Regular, Menlo, Consolas, monospace";
  };
  readonly "type": {
    readonly "body": "15px";
    readonly "lead": "18px";
    readonly "title": "28px";
    readonly "display": "56px";
    readonly "label": "12px";
    readonly "small": "13px";
    readonly "display-fluid": "clamp(44px, 6vw, 80px)";
    readonly "title-fluid": "clamp(28px, 3.2vw, 40px)";
  };
  readonly "leading": {
    readonly "body": "1.55";
    readonly "lead": "1.5";
    readonly "title": "1.15";
    readonly "display": "1.02";
    readonly "label": "1.2";
  };
  readonly "tracking": {
    readonly "display": "-0.04em";
    readonly "title": "-0.025em";
    readonly "label": "0.06em";
  };
  readonly "weight": {
    readonly "regular": "400";
    readonly "medium": "500";
    readonly "strong": "600";
  };
  readonly "space": {
    readonly "1": "4px";
    readonly "2": "8px";
    readonly "3": "12px";
    readonly "4": "16px";
    readonly "5": "24px";
    readonly "6": "32px";
    readonly "7": "48px";
    readonly "8": "64px";
    readonly "9": "96px";
    readonly "10": "128px";
    readonly "11": "160px";
  };
  readonly "grid": {
    readonly "unit": "4px";
    readonly "titlebar": "44px";
    readonly "pane-projects": "232px";
    readonly "pane-findings": "360px";
    readonly "columns": "12";
    readonly "gutter": "24px";
    readonly "margin": "32px";
    readonly "margin-sm": "20px";
    readonly "site-max": "1200px";
    readonly "window-max": "1120px";
    readonly "prose-max": "640px";
    readonly "row": "44px";
    readonly "control": "36px";
    readonly "control-lg": "44px";
    readonly "cli-cols": "80";
    readonly "cli-indent": "2";
  };
  readonly "radius": {
    readonly "control": "10px";
    readonly "card": "12px";
    readonly "window": "16px";
    readonly "pill": "999px";
  };
  readonly "motion": {
    readonly "duration-fast": "120ms";
    readonly "duration": "180ms";
    readonly "duration-slow": "240ms";
    readonly "ease": "cubic-bezier(0.2, 0, 0, 1)";
  };
  readonly "color": {
    readonly "light": {
      readonly "bg": "#f6f7f9";
      readonly "bg-1": "#ffffff";
      readonly "bg-2": "#f1f3f6";
      readonly "bg-3": "#e8ebf0";
      readonly "line": "#e1e5eb";
      readonly "line-2": "#cdd3dc";
      readonly "fg": "#0e1220";
      readonly "fg-2": "#454d60";
      readonly "fg-3": "#596173";
      readonly "key": "#3b43d6";
      readonly "key-2": "#2f36b8";
      readonly "key-ink": "#ffffff";
      readonly "key-bg": "rgba(59, 67, 214, 0.08)";
      readonly "ok": "#0d6b32";
      readonly "ok-bg": "rgba(13, 107, 50, 0.08)";
      readonly "add": "#0d6b32";
      readonly "add-bg": "rgba(13, 107, 50, 0.08)";
      readonly "del": "#b0261b";
      readonly "del-bg": "rgba(176, 38, 27, 0.07)";
      readonly "sev-critical": "#b0261b";
      readonly "sev-high": "#9a4600";
      readonly "sev-medium": "#765600";
      readonly "sev-low": "#575d69";
      readonly "sev-info": "#1a5f7c";
      readonly "scrim": "rgba(14, 18, 32, 0.32)";
      readonly "shadow-sm": "0 1px 2px rgba(14, 18, 32, 0.06), 0 1px 1px rgba(14, 18, 32, 0.04)";
      readonly "shadow": "0 4px 12px rgba(14, 18, 32, 0.06), 0 1px 3px rgba(14, 18, 32, 0.05)";
      readonly "shadow-lg": "0 32px 64px -16px rgba(24, 40, 90, 0.22), 0 12px 24px -8px rgba(24, 40, 90, 0.10)";
      readonly "sky-top": "#bcd5f5";
      readonly "sky-mid": "#dbe8f8";
      readonly "sky-bottom": "#f6f7f9";
      readonly "cloud": "rgba(255, 255, 255, 0.85)";
      readonly "lp-cat-data": "#1f5fbf";
      readonly "lp-cat-secrets": "#7a3fc0";
      readonly "lp-cat-auth": "#0f6e66";
      readonly "lp-cat-payments": "#3b7212";
      readonly "lp-cat-dependencies": "#9e3076";
      readonly "lp-cat-config": "#4a5868";
      readonly "lp-cat-ai-cost": "#5a6510";
      readonly "lp-cat-privacy": "#4549b8";
      readonly "lp-cat-other": "#575d69";
    };
    readonly "dark": {
      readonly "bg": "#0c0e14";
      readonly "bg-1": "#12151d";
      readonly "bg-2": "#171b24";
      readonly "bg-3": "#1e232e";
      readonly "line": "#272c38";
      readonly "line-2": "#363d4b";
      readonly "fg": "#eef0f5";
      readonly "fg-2": "#a9b0bf";
      readonly "fg-3": "#959cac";
      readonly "key": "#8f97ff";
      readonly "key-2": "#a9afff";
      readonly "key-ink": "#0c0e14";
      readonly "key-bg": "rgba(143, 151, 255, 0.11)";
      readonly "ok": "#4cd47f";
      readonly "ok-bg": "rgba(76, 212, 127, 0.08)";
      readonly "add": "#4cd47f";
      readonly "add-bg": "rgba(76, 212, 127, 0.09)";
      readonly "del": "#ff7a70";
      readonly "del-bg": "rgba(255, 122, 112, 0.09)";
      readonly "sev-critical": "#ff7a70";
      readonly "sev-high": "#ff9f45";
      readonly "sev-medium": "#e2b852";
      readonly "sev-low": "#a3a8b2";
      readonly "sev-info": "#6cc3dc";
      readonly "scrim": "rgba(0, 0, 0, 0.6)";
      readonly "shadow-sm": "0 1px 2px rgba(0, 0, 0, 0.4)";
      readonly "shadow": "0 4px 12px rgba(0, 0, 0, 0.35), 0 0 0 1px rgba(255, 255, 255, 0.03)";
      readonly "shadow-lg": "0 32px 80px -16px rgba(0, 0, 0, 0.6), 0 0 0 1px rgba(255, 255, 255, 0.05), 0 0 120px -40px rgba(143, 151, 255, 0.25)";
      readonly "sky-top": "#141a33";
      readonly "sky-mid": "#10142a";
      readonly "sky-bottom": "#0c0e14";
      readonly "cloud": "rgba(143, 151, 255, 0.06)";
      readonly "lp-cat-data": "#8ab4f8";
      readonly "lp-cat-secrets": "#c58af9";
      readonly "lp-cat-auth": "#5fc9bf";
      readonly "lp-cat-payments": "#8fd16a";
      readonly "lp-cat-dependencies": "#e58fc6";
      readonly "lp-cat-config": "#a7b4c2";
      readonly "lp-cat-ai-cost": "#b8c97a";
      readonly "lp-cat-privacy": "#b3b8ff";
      readonly "lp-cat-other": "#a9b0bf";
    };
    readonly "terminal": {
      readonly "t-bg": "#0f1117";
      readonly "t-line": "#262a35";
      readonly "t-fg": "#d7dae0";
      readonly "t-dim": "#8b919d";
      readonly "t-key": "#8f97ff";
      readonly "t-r": "#ff7a70";
      readonly "t-o": "#ff9f45";
      readonly "t-y": "#e2b852";
      readonly "t-b": "#6cc3dc";
      readonly "t-m": "#a3a8b2";
      readonly "t-g": "#4cd47f";
    };
  };
  readonly "gradient": {
    readonly "sky": "linear-gradient(180deg, var(--sky-top) 0%, var(--sky-mid) 55%, var(--sky-bottom) 100%)";
  };
  readonly "ansi": {
    readonly "bg-dark": "#0f1117";
    readonly "bg-light": "#ffffff";
    readonly "xterm-bg-dark": "#0e0e0e";
    readonly "roles": {
      readonly "fg": {
        readonly "true-dark": "#d7dae0";
        readonly "true-light": "#1f2430";
        readonly "dark": 252;
        readonly "light": 235;
        readonly "basic": 7;
        readonly "hex-dark": "#d0d0d0";
        readonly "hex-light": "#262626";
      };
      readonly "dim": {
        readonly "true-dark": "#8b919d";
        readonly "true-light": "#5c6370";
        readonly "dark": 245;
        readonly "light": 241;
        readonly "basic": 8;
        readonly "hex-dark": "#8a8a8a";
        readonly "hex-light": "#626262";
      };
      readonly "line": {
        readonly "true-dark": "#5a6070";
        readonly "true-light": "#6b7280";
        readonly "dark": 241;
        readonly "light": 244;
        readonly "basic": 8;
        readonly "hex-dark": "#626262";
        readonly "hex-light": "#808080";
        readonly "decorative": true;
      };
      readonly "key": {
        readonly "true-dark": "#8f97ff";
        readonly "true-light": "#3b43d6";
        readonly "dark": 105;
        readonly "light": 62;
        readonly "basic": 12;
        readonly "hex-dark": "#8787ff";
        readonly "hex-light": "#5f5fd7";
      };
      readonly "critical": {
        readonly "true-dark": "#ff7a70";
        readonly "true-light": "#b0261b";
        readonly "dark": 203;
        readonly "light": 160;
        readonly "basic": 9;
        readonly "hex-dark": "#ff5f5f";
        readonly "hex-light": "#d70000";
      };
      readonly "high": {
        readonly "true-dark": "#ff9f45";
        readonly "true-light": "#9a4600";
        readonly "dark": 208;
        readonly "light": 130;
        readonly "basic": 3;
        readonly "hex-dark": "#ff8700";
        readonly "hex-light": "#af5f00";
      };
      readonly "medium": {
        readonly "true-dark": "#e2b852";
        readonly "true-light": "#765600";
        readonly "dark": 179;
        readonly "light": 94;
        readonly "basic": 11;
        readonly "hex-dark": "#d7af5f";
        readonly "hex-light": "#875f00";
      };
      readonly "low": {
        readonly "true-dark": "#a3a8b2";
        readonly "true-light": "#575d69";
        readonly "dark": 248;
        readonly "light": 242;
        readonly "basic": 7;
        readonly "hex-dark": "#a8a8a8";
        readonly "hex-light": "#6c6c6c";
      };
      readonly "info": {
        readonly "true-dark": "#6cc3dc";
        readonly "true-light": "#1a5f7c";
        readonly "dark": 116;
        readonly "light": 24;
        readonly "basic": 14;
        readonly "hex-dark": "#87d7d7";
        readonly "hex-light": "#005f87";
      };
      readonly "ok": {
        readonly "true-dark": "#4cd47f";
        readonly "true-light": "#0d6b32";
        readonly "dark": 77;
        readonly "light": 28;
        readonly "basic": 10;
        readonly "hex-dark": "#5fd75f";
        readonly "hex-light": "#008700";
      };
      readonly "del": {
        readonly "true-dark": "#ff7a70";
        readonly "true-light": "#b0261b";
        readonly "dark": 203;
        readonly "light": 160;
        readonly "basic": 9;
        readonly "hex-dark": "#ff5f5f";
        readonly "hex-light": "#d70000";
      };
    };
    readonly "glyphs": {
      readonly "critical": {
        readonly "utf8": "■";
        readonly "ascii": "#";
      };
      readonly "high": {
        readonly "utf8": "◆";
        readonly "ascii": "*";
      };
      readonly "medium": {
        readonly "utf8": "▲";
        readonly "ascii": "^";
      };
      readonly "low": {
        readonly "utf8": "●";
        readonly "ascii": "o";
      };
      readonly "info": {
        readonly "utf8": "○";
        readonly "ascii": ".";
      };
      readonly "ok": {
        readonly "utf8": "✓";
        readonly "ascii": "+";
      };
      readonly "bar-full": {
        readonly "utf8": "█";
        readonly "ascii": "#";
      };
      readonly "bar-empty": {
        readonly "utf8": "░";
        readonly "ascii": "-";
      };
      readonly "box-tl": {
        readonly "utf8": "╭";
        readonly "ascii": "+";
      };
      readonly "box-tr": {
        readonly "utf8": "╮";
        readonly "ascii": "+";
      };
      readonly "box-bl": {
        readonly "utf8": "╰";
        readonly "ascii": "+";
      };
      readonly "box-br": {
        readonly "utf8": "╯";
        readonly "ascii": "+";
      };
      readonly "box-h": {
        readonly "utf8": "─";
        readonly "ascii": "-";
      };
      readonly "box-v": {
        readonly "utf8": "│";
        readonly "ascii": "|";
      };
    };
  };
};
export default tokens;
