// GENERATED from packages/tokens/tokens-v2.json by scripts/build.mjs. Do not edit.
export declare const tokens: {
  readonly "font": {
    readonly "mono": "\"Geist Mono Variable\", ui-monospace, SFMono-Regular, Menlo, Consolas, monospace";
    readonly "sans": "\"Geist Variable\", ui-sans-serif, system-ui, -apple-system, \"Segoe UI\", sans-serif";
  };
  readonly "type": {
    readonly "body": "13px";
    readonly "title": "20px";
    readonly "display": "40px";
    readonly "label": "11px";
    readonly "display-fluid": "clamp(40px, 5.6vw, 72px)";
  };
  readonly "leading": {
    readonly "body": "1.5";
    readonly "title": "1.2";
    readonly "display": "1";
    readonly "label": "1.2";
  };
  readonly "tracking": {
    readonly "display": "-0.045em";
    readonly "title": "-0.02em";
    readonly "label": "0.08em";
  };
  readonly "weight": {
    readonly "regular": "400";
    readonly "medium": "520";
    readonly "strong": "640";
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
  };
  readonly "grid": {
    readonly "unit": "4px";
    readonly "titlebar": "36px";
    readonly "sidebar": "224px";
    readonly "columns": "12";
    readonly "gutter": "24px";
    readonly "margin": "32px";
    readonly "margin-sm": "16px";
    readonly "content-max": "1040px";
    readonly "site-max": "1200px";
    readonly "row": "40px";
    readonly "control": "32px";
    readonly "control-lg": "40px";
    readonly "cli-cols": "80";
    readonly "cli-indent": "2";
    readonly "cli-label": "14";
  };
  readonly "radius": {
    readonly "none": "0";
    readonly "notch": "6px";
  };
  readonly "motion": {
    readonly "duration-fast": "120ms";
    readonly "duration": "160ms";
    readonly "duration-slow": "220ms";
    readonly "ease": "cubic-bezier(0.2, 0, 0, 1)";
  };
  readonly "color": {
    readonly "dark": {
      readonly "bg": "#0d0d0c";
      readonly "bg-1": "#121211";
      readonly "bg-2": "#181817";
      readonly "bg-3": "#1f1f1d";
      readonly "line": "#2a2a27";
      readonly "line-2": "#3a3a36";
      readonly "fg": "#eeede8";
      readonly "fg-2": "#acaba4";
      readonly "fg-3": "#94938c";
      readonly "key": "#8f97ff";
      readonly "key-ink": "#0d0d0c";
      readonly "key-bg": "rgba(143, 151, 255, 0.10)";
      readonly "ok": "#4cd47f";
      readonly "ok-bg": "rgba(76, 212, 127, 0.08)";
      readonly "add": "#4cd47f";
      readonly "add-bg": "rgba(76, 212, 127, 0.09)";
      readonly "del": "#ff7a70";
      readonly "del-bg": "rgba(255, 122, 112, 0.09)";
      readonly "sev-critical": "#ff7a70";
      readonly "sev-high": "#ff9f45";
      readonly "sev-medium": "#e2b852";
      readonly "sev-low": "#a3a7ad";
      readonly "sev-info": "#6cc3dc";
      readonly "scrim": "rgba(0, 0, 0, 0.62)";
      readonly "shadow": "0 16px 48px rgba(0, 0, 0, 0.45)";
      readonly "lp-cat-data": "#8ab4f8";
      readonly "lp-cat-secrets": "#c58af9";
      readonly "lp-cat-auth": "#5fc9bf";
      readonly "lp-cat-payments": "#8fd16a";
      readonly "lp-cat-dependencies": "#e58fc6";
      readonly "lp-cat-config": "#a7b4c2";
      readonly "lp-cat-ai-cost": "#b8c97a";
      readonly "lp-cat-privacy": "#b3b8ff";
      readonly "lp-cat-other": "#acaba4";
    };
    readonly "light": {
      readonly "bg": "#f7f6f2";
      readonly "bg-1": "#f2f1ec";
      readonly "bg-2": "#ecebe5";
      readonly "bg-3": "#e4e3dc";
      readonly "line": "#dad9d1";
      readonly "line-2": "#c6c5bb";
      readonly "fg": "#12120f";
      readonly "fg-2": "#4b4a44";
      readonly "fg-3": "#5c5b54";
      readonly "key": "#3a40d0";
      readonly "key-ink": "#ffffff";
      readonly "key-bg": "rgba(58, 64, 208, 0.08)";
      readonly "ok": "#0c6a2f";
      readonly "ok-bg": "rgba(12, 106, 47, 0.08)";
      readonly "add": "#0c6a2f";
      readonly "add-bg": "rgba(12, 106, 47, 0.08)";
      readonly "del": "#ad2419";
      readonly "del-bg": "rgba(173, 36, 25, 0.07)";
      readonly "sev-critical": "#ad2419";
      readonly "sev-high": "#934400";
      readonly "sev-medium": "#735409";
      readonly "sev-low": "#575a5f";
      readonly "sev-info": "#1b5f79";
      readonly "scrim": "rgba(18, 18, 15, 0.38)";
      readonly "shadow": "0 16px 48px rgba(18, 18, 15, 0.16)";
      readonly "lp-cat-data": "#1f5fbf";
      readonly "lp-cat-secrets": "#7a3fc0";
      readonly "lp-cat-auth": "#0f6e66";
      readonly "lp-cat-payments": "#3b7212";
      readonly "lp-cat-dependencies": "#9e3076";
      readonly "lp-cat-config": "#4a5868";
      readonly "lp-cat-ai-cost": "#5a6510";
      readonly "lp-cat-privacy": "#4549b8";
      readonly "lp-cat-other": "#575a5f";
    };
    readonly "terminal": {
      readonly "t-bg": "#0e0e0e";
      readonly "t-line": "#262626";
      readonly "t-fg": "#d0d0d0";
      readonly "t-dim": "#8a8a8a";
      readonly "t-key": "#8787ff";
      readonly "t-r": "#ff5f5f";
      readonly "t-o": "#ff8700";
      readonly "t-y": "#d7af5f";
      readonly "t-b": "#87d7d7";
      readonly "t-m": "#a8a8a8";
      readonly "t-g": "#5fd75f";
    };
  };
  readonly "ansi": {
    readonly "bg-dark": "#0e0e0e";
    readonly "bg-light": "#ffffff";
    readonly "roles": {
      readonly "fg": {
        readonly "dark": 252;
        readonly "light": 235;
        readonly "basic": 7;
        readonly "hex-dark": "#d0d0d0";
        readonly "hex-light": "#262626";
      };
      readonly "dim": {
        readonly "dark": 245;
        readonly "light": 241;
        readonly "basic": 8;
        readonly "hex-dark": "#8a8a8a";
        readonly "hex-light": "#626262";
      };
      readonly "key": {
        readonly "dark": 105;
        readonly "light": 62;
        readonly "basic": 12;
        readonly "hex-dark": "#8787ff";
        readonly "hex-light": "#5f5fd7";
      };
      readonly "critical": {
        readonly "dark": 203;
        readonly "light": 160;
        readonly "basic": 9;
        readonly "hex-dark": "#ff5f5f";
        readonly "hex-light": "#d70000";
      };
      readonly "high": {
        readonly "dark": 208;
        readonly "light": 130;
        readonly "basic": 3;
        readonly "hex-dark": "#ff8700";
        readonly "hex-light": "#af5f00";
      };
      readonly "medium": {
        readonly "dark": 179;
        readonly "light": 94;
        readonly "basic": 11;
        readonly "hex-dark": "#d7af5f";
        readonly "hex-light": "#875f00";
      };
      readonly "low": {
        readonly "dark": 248;
        readonly "light": 242;
        readonly "basic": 7;
        readonly "hex-dark": "#a8a8a8";
        readonly "hex-light": "#6c6c6c";
      };
      readonly "info": {
        readonly "dark": 116;
        readonly "light": 24;
        readonly "basic": 14;
        readonly "hex-dark": "#87d7d7";
        readonly "hex-light": "#005f87";
      };
      readonly "ok": {
        readonly "dark": 77;
        readonly "light": 28;
        readonly "basic": 10;
        readonly "hex-dark": "#5fd75f";
        readonly "hex-light": "#008700";
      };
      readonly "del": {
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
    };
  };
};
export default tokens;
