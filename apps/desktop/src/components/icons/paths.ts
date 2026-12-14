// SPDX-License-Identifier: AGPL-3.0-only
// Lockpick icons, drawn for this app on a 16 px grid: 1.5 px stroke, square caps,
// mitered joins, no rounded corners (the Keyway symbol's language). Drawn here, not
// copied: the metaphors follow Lucide (ISC) so they read at a glance. Icon.svelte keeps
// the stroke at 1.5 px at any size, so 16 and 20 px render the same weight.
//
// Each entry is one path. A dot is a zero-length segment ("v0.01"): with square caps
// it renders as a 1.5 px square, the same mark as the logo's dot on the "i".

export const icons = {
  // navigation
  home: "M2.75 7 8 2.75 13.25 7v6.25H2.75Z M6.5 13.25V9.5h3v3.75",
  report: "M3.25 1.75h6.25l3.25 3.25v9.25h-9.5Z M9.5 1.75V5h3.25 M5.75 8.25h4.5 M5.75 11h4.5",
  history: "M3.36 5.54A5.25 5.25 0 1 1 2.75 8 M3.25 2.75V5.5H6 M8 5v3.25l2.25 1.5",
  settings: "M1.75 4.5h3.5 M8.75 4.5h5.5 M1.75 11.5h7.5 M12.75 11.5h1.5 M5.25 3h3.5v3h-3.5Z M9.25 10h3.5v3h-3.5Z",
  folder: "M1.75 3h4.5l1.5 1.75h6.5v8.5H1.75Z M1.75 7h12.5",
  search: "M11.25 7A4.25 4.25 0 1 1 2.75 7 4.25 4.25 0 0 1 11.25 7Z M10.25 10.25l3.75 3.75",
  filter: "M2 4h12 M4.25 8h7.5 M6.5 12h3",
  terminal: "M2 2.75h12v10.5H2Z M4.75 6l2 2-2 2 M8.5 10.25h2.75",
  command: "M5.5 5.5h5v5h-5Z M5.5 5.5V4A1.75 1.75 0 1 0 3.75 5.75H5.5 M10.5 5.5V4a1.75 1.75 0 1 1 1.75 1.75H10.5 M5.5 10.5V12A1.75 1.75 0 1 1 3.75 10.25H5.5 M10.5 10.5V12a1.75 1.75 0 1 0 1.75-1.75H10.5",

  // actions
  fix: "M2.5 13.5 7.4 8.6 M13.4 4.6A3.5 3.5 0 1 1 11.4 2.6L9.75 4.25v2h2Z",
  proof: "M4.25 4.25h7.5v7.5h-7.5Z M8 1.5v4.25 M8 10.25v4.25 M1.5 8h4.25 M10.25 8h4.25",
  rescan: "M13.25 8A5.25 5.25 0 1 1 11.71 4.29 M12.75 1.75V4.5H10",
  // folder watch (D19): an open eye, the pupil a square dot
  eye: "M1.5 8C3 5 5.25 3.5 8 3.5S13 5 14.5 8C13 11 10.75 12.5 8 12.5S3 11 1.5 8Z M8 8v0.01",
  undo: "M5.25 3 2.5 5.75 5.25 8.5 M2.5 5.75h7a3.5 3.5 0 0 1 0 7h-3",
  copy: "M5.25 5.25h8.5v8.5h-8.5Z M10.75 5.25V2.25h-8.5v8.5h3",
  export: "M8 1.75v8.5 M4.5 6.75 8 10.25l3.5-3.5 M2.25 13.75h11.5",
  external: "M9.75 2.25h4v4 M13.75 2.25 7.75 8.25 M11.75 9.5v4.25h-9.5v-9.5H6.5",
  edit: "M10.5 2.5l3 3-8 8H2.5v-3Z M8.75 4.25l3 3",
  close: "M3.75 3.75l8.5 8.5 M12.25 3.75l-8.5 8.5",
  // two scans side by side, one taking away and one adding (D5)
  compare: "M1.75 2.75h5v10.5h-5Z M9.25 2.75h5v10.5h-5Z M3.5 8h1.5 M11 8h1.5 M11.75 7.25v1.5",

  // status
  check: "M2.75 8.5 6.25 12 13.25 4.5",
  verified: "M8 1.5 13.25 3.25v5L8 14.25 2.75 8.25v-5Z M5.5 7.75l1.75 1.75 3.25-3.25",
  warning: "M8 1.75 14.5 13.75h-13Z M8 6.25V9.5 M8 11.75v0.01",
  error: "M2.25 2.25h11.5v11.5H2.25Z M5.5 5.5l5 5 M10.5 5.5l-5 5",
  info: "M2.25 2.25h11.5v11.5H2.25Z M8 7.25v4 M8 4.75v0.01",
  lock: "M3 7.25h10v6.5H3Z M5.25 7.25v-2.5a2.75 2.75 0 0 1 5.5 0v2.5 M8 9.75v1.5",

  // disclosure
  "chevron-right": "M6 3.5 10.5 8 6 12.5",
  "chevron-down": "M3.5 6 8 10.5 12.5 6",

  // window controls (D14: the Windows title bar draws its own)
  minimize: "M3.5 8h9",
  maximize: "M3.75 3.75h8.5v8.5h-8.5Z",
  restore: "M3.75 6h6.25v6.25H3.75Z M6 6V3.75h6.25V10H10",

  // v0.3 (design/v0.3/assets/icons.js), drawn the same way. The attack path is the
  // keyway step from the symbol, turned into a route.
  path: "M1.75 13.25h4v-4.5h4.5v-4.5h4 M11.75 2 14 4.25l-2.25 2.25",
  projects: "M2.25 2.25h4.75v4.75H2.25Z M9 2.25h4.75v4.75H9Z M2.25 9h4.75v4.75H2.25Z M9 9h4.75v4.75H9Z",
  // a repository: a book with the bookmark ribbon cut square
  repo: "M3.25 12.25V2.25h9.5v9.5H4.75a1.5 1.5 0 0 0 0 3h8 M6 11.75v3.5l1.25-1 1.25 1v-3.5",
  pr: "M4 2.25v11.5 M12 7v6.75 M12 7c0-2-1.25-2.75-3.5-2.75H6.75 M8.5 2.5 6.75 4.25 8.5 6",
  account: "M10.75 5a2.75 2.75 0 1 1-5.5 0 2.75 2.75 0 0 1 5.5 0Z M2.75 14.25c.75-2.75 2.75-4.25 5.25-4.25s4.5 1.5 5.25 4.25",
  news: "M2.25 2.25h11.5v11.5H2.25Z M5 5.25h6 M5 8h6 M5 10.75h3.25",
  chat: "M2.25 2.75h11.5v8.5H6.75l-3 2.5v-2.5h-1.5Z",
  key: "M9.25 6.75a3.25 3.25 0 1 1 3.25 3.25 M10 9.25 2.25 14 M4.25 12.75l1.5 1.5 M6 11.75l1.25 1.25 M12 5v0.01",
  arrow: "M2.25 8h11 M9.25 4l4 4-4 4",
  plus: "M8 2.75v10.5 M2.75 8h10.5",
  globe: "M14.25 8A6.25 6.25 0 1 1 1.75 8a6.25 6.25 0 0 1 12.5 0Z M1.75 8h12.5 M8 1.75c-2.25 2-2.25 10.5 0 12.5 M8 1.75c2.25 2 2.25 10.5 0 12.5",
  database: "M2.75 3.5c0-1 2.35-1.75 5.25-1.75s5.25.75 5.25 1.75v9c0 1-2.35 1.75-5.25 1.75S2.75 13.5 2.75 12.5Z M2.75 3.5c0 1 2.35 1.75 5.25 1.75s5.25-.75 5.25-1.75 M2.75 8c0 1 2.35 1.75 5.25 1.75S13.25 9 13.25 8",
  file: "M3.25 1.75h6.25l3.25 3.25v9.25h-9.5Z M9.5 1.75V5h3.25",
} as const;

export type IconName = keyof typeof icons;
export const iconNames = Object.keys(icons) as IconName[];
